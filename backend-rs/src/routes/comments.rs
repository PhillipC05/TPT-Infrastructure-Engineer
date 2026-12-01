use actix_web::{HttpResponse, web};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{
    CommentCreate, CommentRow, NotificationRow, NotificationsQuery, comment_json, notification_json,
};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::fetch_project;
use crate::state::AppState;
use crate::tx::Db;
use crate::util::{iso_or_now, pagination};

const COMMENT_COLUMNS: &str = "id, project_id, user_id, parent_id, content, created_at, \
    updated_at, COALESCE(is_edited, FALSE) AS is_edited";

const NOTIFICATION_COLUMNS: &str = "id, user_id, project_id, notification_type, title, content, \
    entity_type, entity_id, sender_id, notification_metadata, is_read, read_at, created_at";

/// `@[Display Name](uuid)` — the mention syntax the frontend inserts.
static MENTION_PATTERN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"@\[([^\]]+)\]\(([0-9a-fA-F-]{36})\)").expect("valid mention regex")
});

async fn project_for(
    db: Db,
    project_id: &str,
    user: &AuthUser,
) -> ApiResult<crate::dto::ProjectRow> {
    let uuid = Uuid::parse_str(project_id).map_err(|_| ApiError::not_found("Project not found"))?;
    fetch_project(&mut **db.conn().await, uuid, user.organisation_id)
        .await
        .map_err(|_| ApiError::not_found("Project not found"))
}

pub async fn list_comments(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let project = project_for(db.clone(), &path, &user).await?;
    let rows = sqlx::query_as::<_, CommentRow>(AssertSqlSafe(format!(
        "SELECT {COMMENT_COLUMNS} FROM project_comments \
         WHERE project_id = $1 AND COALESCE(is_archived, FALSE) = FALSE \
         ORDER BY created_at ASC"
    )))
    .bind(project.id)
    .fetch_all(&mut **db.conn().await)
    .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(comment_json).collect::<Vec<_>>()))
}

pub async fn create_comment(
    req: actix_web::HttpRequest,
    state: web::Data<AppState>,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    payload: web::Json<CommentCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let project = project_for(db.clone(), &path, &user).await?;
    let body = payload.into_inner();
    body.validate()?;

    if let Some(parent) = body.parent_id {
        let exists: Option<(i64,)> =
            sqlx::query_as("SELECT id FROM project_comments WHERE id = $1 AND project_id = $2")
                .bind(parent)
                .bind(project.id)
                .fetch_optional(&mut **db.conn().await)
                .await?;
        if exists.is_none() {
            return Err(ApiError::not_found("Parent comment not found"));
        }
    }

    let comment = sqlx::query_as::<_, CommentRow>(AssertSqlSafe(format!(
        "INSERT INTO project_comments (project_id, user_id, parent_id, content) \
         VALUES ($1, $2, $3, $4) RETURNING {COMMENT_COLUMNS}"
    )))
    .bind(project.id)
    .bind(user.id)
    .bind(body.parent_id)
    .bind(&body.content)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let sender_name = user.full_name();
    let mut pending_pushes: Vec<(String, Value)> = Vec::new();
    let mut mentions_count = 0_usize;

    let mut notified = std::collections::HashSet::new();
    for caps in MENTION_PATTERN.captures_iter(&body.content) {
        let Ok(mentioned_id) = Uuid::parse_str(&caps[2]) else {
            continue;
        };
        if !notified.insert(mentioned_id) {
            continue;
        }
        // Only active members of the same organisation can be mentioned.
        let mentioned: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM users WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2 \
             AND COALESCE(is_active, TRUE) = TRUE",
        )
        .bind(mentioned_id)
        .bind(user.organisation_id)
        .fetch_optional(&mut **db.conn().await)
        .await?;
        if mentioned.is_none() {
            continue;
        }

        sqlx::query(
            "INSERT INTO user_mentions (comment_id, mentioned_user_id, mentioned_by_user_id, project_id) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(comment.id)
        .bind(mentioned_id)
        .bind(user.id)
        .bind(project.id)
        .execute(&mut **db.conn().await)
        .await?;

        let title = "You were mentioned in a comment".to_string();
        let content = format!("{sender_name} mentioned you in project {}", project.name);
        let notification = sqlx::query_as::<_, NotificationRow>(AssertSqlSafe(format!(
            "INSERT INTO notifications \
             (user_id, project_id, notification_type, title, content, entity_type, notification_metadata, sender_id) \
             VALUES ($1, $2, 'mention', $3, $4, 'comment', $5, $6) RETURNING {NOTIFICATION_COLUMNS}"
        )))
        .bind(mentioned_id)
        .bind(project.id)
        .bind(&title)
        .bind(&content)
        // Comment ids are BIGSERIAL, so the link lives in metadata rather than entity_id (UUID).
        .bind(json!({"comment_id": comment.id}))
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

        pending_pushes.push((
            mentioned_id.to_string(),
            json!({
                "id": notification.id.to_string(),
                "type": "mention",
                "title": title,
                "content": content,
                "project_id": project.id.to_string(),
                "comment_id": comment.id,
                "created_at": iso_or_now(notification.created_at),
            }),
        ));
        mentions_count += 1;
    }

    // Live pushes run only after the commit, so no client hears about a rolled-back notification.
    for (user_id, notification) in pending_pushes {
        let ws_state = state.clone();
        db.on_commit(move || ws_state.ws.send_notification(&user_id, notification));
    }

    // A failed audit write must fail the request: the error rolls back the comment too.
    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "comment",
        None,
        json!({
            "comment_id": comment.id,
            "project_id": project.id.to_string(),
            "mentions_count": mentions_count,
        }),
    )
    .await?;

    let project_id = project.id.to_string();
    let payload = json!({
        "type": "comment_created",
        "comment_id": comment.id,
        "user_id": user.id.to_string(),
        "user_name": sender_name,
        "parent_id": comment.parent_id,
    });
    let ws_state = state.clone();
    db.on_commit(move || ws_state.ws.broadcast(&project_id, &payload, None));

    Ok(HttpResponse::Created().json(comment_json(&comment)))
}

pub async fn list_notifications(
    db: Db,
    user: AuthUser,
    query: web::Query<NotificationsQuery>,
) -> ApiResult<HttpResponse> {
    let (skip, limit) = pagination(query.skip, query.limit, 200);
    let unread_only = query.unread_only.unwrap_or(false);

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND ($2 = FALSE OR is_read = FALSE)",
    )
    .bind(user.id)
    .bind(unread_only)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let rows = sqlx::query_as::<_, NotificationRow>(AssertSqlSafe(format!(
        "SELECT {NOTIFICATION_COLUMNS} FROM notifications \
         WHERE user_id = $1 AND ($2 = FALSE OR is_read = FALSE) \
         ORDER BY created_at DESC OFFSET $3 LIMIT $4"
    )))
    .bind(user.id)
    .bind(unread_only)
    .bind(skip)
    .bind(limit)
    .fetch_all(&mut **db.conn().await)
    .await?;

    let (name, value) = crate::routes::projects::total_header(total.0);
    Ok(HttpResponse::Ok()
        .insert_header((name, value))
        .json(rows.iter().map(notification_json).collect::<Vec<_>>()))
}

pub async fn mark_notification_read(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = Uuid::parse_str(&path).map_err(|_| ApiError::not_found("Notification not found"))?;
    let result = sqlx::query(
        "UPDATE notifications SET is_read = TRUE, read_at = NOW() WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Notification not found"));
    }
    Ok(HttpResponse::Ok().json(json!({"status": "success"})))
}

pub async fn mark_all_notifications_read(db: Db, user: AuthUser) -> ApiResult<HttpResponse> {
    sqlx::query(
        "UPDATE notifications SET is_read = TRUE, read_at = NOW() \
         WHERE user_id = $1 AND is_read = FALSE",
    )
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;
    Ok(HttpResponse::Ok().json(json!({"status": "success"})))
}

/// Loads a live comment on a project, or 404. Returns its author.
async fn comment_author(db: &Db, project_id: Uuid, comment_id: i64) -> ApiResult<Option<Uuid>> {
    let row: Option<(Option<Uuid>,)> = sqlx::query_as(
        "SELECT user_id FROM project_comments \
         WHERE id = $1 AND project_id = $2 AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(comment_id)
    .bind(project_id)
    .fetch_optional(&mut **db.conn().await)
    .await?;
    row.map(|r| r.0)
        .ok_or_else(|| ApiError::not_found("Comment not found"))
}

/// `PUT /api/projects/{id}/comments/{comment_id}`. Only the author can edit, and the comment is
/// marked edited. Mentions are not re-parsed on edit yet.
pub async fn update_comment(
    req: actix_web::HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, i64)>,
    payload: web::Json<CommentCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, comment_id) = path.into_inner();
    let project = project_for(db.clone(), &project_path, &user).await?;
    let body = payload.into_inner();
    body.validate()?;

    let author = comment_author(&db, project.id, comment_id).await?;
    if author != Some(user.id) {
        return Err(ApiError::forbidden("Only the author can edit this comment"));
    }

    let row = sqlx::query_as::<_, CommentRow>(AssertSqlSafe(format!(
        "UPDATE project_comments SET content = $3, is_edited = TRUE, updated_at = NOW() \
         WHERE id = $1 AND project_id = $2 RETURNING {COMMENT_COLUMNS}"
    )))
    .bind(comment_id)
    .bind(project.id)
    .bind(body.content.trim())
    .fetch_one(&mut **db.conn().await)
    .await?;

    let snapshot = comment_json(&row);
    crate::audit::record_change(&db, &req, &user, audit::Verb::Update, "comment", &snapshot)
        .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}

/// `DELETE /api/projects/{id}/comments/{comment_id}`. The author or an owner can remove a comment.
/// The row is archived, so replies and the audit trail keep their context.
pub async fn delete_comment(
    req: actix_web::HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, i64)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, comment_id) = path.into_inner();
    let project = project_for(db.clone(), &project_path, &user).await?;

    let author = comment_author(&db, project.id, comment_id).await?;
    if author != Some(user.id) && !user.has_role(&["owner"]) {
        return Err(ApiError::forbidden(
            "Only the author or an owner can delete this comment",
        ));
    }

    sqlx::query("UPDATE project_comments SET is_archived = TRUE WHERE id = $1 AND project_id = $2")
        .bind(comment_id)
        .bind(project.id)
        .execute(&mut **db.conn().await)
        .await?;

    audit::record_change(
        &db,
        &req,
        &user,
        audit::Verb::Delete,
        "comment",
        &json!({"id": comment_id, "project_id": project.id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}
