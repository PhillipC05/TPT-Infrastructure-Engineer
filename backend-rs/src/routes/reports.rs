use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{PaginationQuery, ReportRow, report_json};
use crate::error::{ApiError, ApiResult};
use crate::report;
use crate::routes::common::{estimate_rows, fetch_project, parse_uuid, task_rows};
use crate::tx::Db;

const REPORT_COLUMNS: &str = "id, project_id, title, report_type, status, format, content, \
created_at, updated_at";

pub async fn list_templates(_user: AuthUser) -> ApiResult<HttpResponse> {
    Ok(HttpResponse::Ok().json(report::templates()))
}

pub async fn list_reports(
    db: Db,
    user: AuthUser,
    query: web::Query<PaginationQuery>,
) -> ApiResult<HttpResponse> {
    let skip = query.skip.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(100).clamp(0, 200);
    let sql = format!(
        "SELECT {REPORT_COLUMNS} FROM generated_reports \
         WHERE organisation_id IS NOT DISTINCT FROM $1 ORDER BY created_at DESC OFFSET $2 LIMIT $3"
    );
    let rows = sqlx::query_as::<_, ReportRow>(AssertSqlSafe(sql))
        .bind(user.organisation_id)
        .bind(skip)
        .bind(limit)
        .fetch_all(&mut **db.conn().await)
        .await?;

    let project_ids: Vec<Uuid> = rows.iter().filter_map(|r| r.project_id).collect();
    let mut names: std::collections::HashMap<Uuid, String> = std::collections::HashMap::new();
    if !project_ids.is_empty() {
        let projects: Vec<(Uuid, String)> =
            sqlx::query_as("SELECT id, name FROM projects WHERE id = ANY($1)")
                .bind(&project_ids)
                .fetch_all(&mut **db.conn().await)
                .await?;
        for (id, name) in projects {
            names.insert(id, name);
        }
    }

    let payload: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut value = report_json(row, false);
            let name = row
                .project_id
                .and_then(|id| names.get(&id).cloned())
                .unwrap_or_else(|| "—".to_string());
            if let Some(map) = value.as_object_mut() {
                map.insert("project_name".to_string(), json!(name));
            }
            value
        })
        .collect();

    Ok(HttpResponse::Ok().json(payload))
}

pub async fn get_report(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = parse_uuid(&path, "Report")?;
    let sql = format!(
        "SELECT {REPORT_COLUMNS} FROM generated_reports WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2"
    );
    let row = sqlx::query_as::<_, ReportRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(user.organisation_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Report not found"))?;

    let mut value = report_json(&row, true);
    if let Some(project_id) = row.project_id {
        let name: Option<(String,)> = sqlx::query_as("SELECT name FROM projects WHERE id = $1")
            .bind(project_id)
            .fetch_optional(&mut **db.conn().await)
            .await?;
        if let Some(map) = value.as_object_mut() {
            map.insert(
                "project_name".to_string(),
                json!(name.map(|n| n.0).unwrap_or_else(|| "—".to_string())),
            );
        }
    }
    Ok(HttpResponse::Ok().json(value))
}

pub async fn create_report(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    body: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let project_id_raw = body.get("project_id").and_then(Value::as_str);
    let content_obj = body.get("content");
    let template_id = body
        .get("template_id")
        .and_then(Value::as_str)
        .or_else(|| {
            content_obj
                .and_then(|c| c.get("template_id"))
                .and_then(Value::as_str)
        })
        .map(|s| s.to_string());

    let title = body
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    let selected_sections: Vec<String> = body
        .get("selected_sections")
        .and_then(Value::as_array)
        .or_else(|| {
            content_obj
                .and_then(|c| c.get("sections"))
                .and_then(Value::as_array)
        })
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let mut report_type = body
        .get("report_type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    if title.is_empty() {
        return Err(ApiError::unprocessable("title is required"));
    }
    let Some(project_id_raw) = project_id_raw else {
        return Err(ApiError::unprocessable("project_id is required"));
    };
    let project_id = parse_uuid(project_id_raw, "Project")?;
    let project = fetch_project(&mut **db.conn().await, project_id, user.organisation_id).await?;

    let template_meta = template_id.as_deref().and_then(report::template_meta);

    if report_type.is_empty()
        && let Some(ref meta) = template_meta
        && let Some(value) = meta.get("report_type").and_then(Value::as_str)
    {
        report_type = value.to_string();
    }

    let estimates = estimate_rows(&mut **db.conn().await, project_id).await?;
    let tasks = task_rows(&mut **db.conn().await, project_id).await?;

    let section_ids: Vec<String> = if selected_sections.is_empty() {
        template_meta
            .as_ref()
            .and_then(|meta| meta.get("sections"))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|s| s.get("section_id").and_then(Value::as_str))
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default()
    } else {
        selected_sections.clone()
    };

    let mut sections = serde_json::Map::new();
    for sid in &section_ids {
        sections.insert(
            sid.clone(),
            report::build_section_content(sid, &project, &estimates, &tasks),
        );
    }

    let content = json!({
        "template_id": template_id,
        "selected_sections": section_ids,
        "sections": Value::Object(sections),
    });

    let format = body
        .get("format")
        .and_then(Value::as_str)
        .unwrap_or("html")
        .to_string();

    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let sql = format!(
        "INSERT INTO generated_reports (organisation_id, project_id, title, report_type, status, \
         format, content, created_by) VALUES ($1, $2, $3, $4, 'draft', $5, $6, $7) \
         RETURNING {REPORT_COLUMNS}"
    );
    let row = sqlx::query_as::<_, ReportRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(project_id)
        .bind(&title)
        .bind(&report_type)
        .bind(&format)
        .bind(&content)
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let mut value = report_json(&row, true);
    if let Some(map) = value.as_object_mut() {
        map.insert("project_name".to_string(), json!(project.name));
    }
    let snapshot = value;
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "report",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn delete_report(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = parse_uuid(&path, "Report")?;
    let result = sqlx::query(
        "DELETE FROM generated_reports WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2",
    )
    .bind(id)
    .bind(user.organisation_id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Report not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "report",
        &serde_json::json!({"id": id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

async fn load_report(db: Db, user: &AuthUser, report_id: &str) -> ApiResult<ReportRow> {
    let id = parse_uuid(report_id, "Report")?;
    let sql = format!(
        "SELECT {REPORT_COLUMNS} FROM generated_reports WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2"
    );
    sqlx::query_as::<_, ReportRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(user.organisation_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Report not found"))
}

/// Roles that may approve or reject a report. Everyone else can prepare and submit one.
const APPROVER_ROLES: [&str; 3] = ["owner", "engineer", "project_manager"];

/// The status moves a user may make with `PATCH /api/reports/{id}/status`. Approval and rejection
/// have their own endpoints, so the approver and the reason are always recorded.
const REPORT_MOVES: &[(&str, &str)] = &[
    ("draft", "submitted"),
    ("submitted", "under_review"),
    ("submitted", "draft"),
    ("rejected", "draft"),
    ("rejected", "submitted"),
];

/// Statuses from which a report can be approved or rejected.
const DECIDABLE_STATUSES: [&str; 2] = ["submitted", "under_review"];

fn may_move(from: &str, to: &str) -> bool {
    REPORT_MOVES.iter().any(|(f, t)| *f == from && *t == to)
}

/// Records who decided a report, and when, in the report's content. The record stays with the
/// report, so the decision can be read back without the audit log.
fn record_decision(
    content: Option<Value>,
    decision: &str,
    user: &AuthUser,
    reason: Option<&str>,
) -> Value {
    let mut content = content.unwrap_or_else(|| json!({}));
    if let Some(map) = content.as_object_mut() {
        if let Some(reason) = reason {
            map.insert("rejection_reason".to_string(), json!(reason));
        }
        map.insert(
            "decision".to_string(),
            json!({
                "outcome": decision,
                "by": user.id.to_string(),
                "by_name": user.full_name(),
                "at": chrono::Utc::now().to_rfc3339(),
                "reason": reason,
            }),
        );
    }
    content
}

pub async fn approve_report(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_role(&APPROVER_ROLES)?;
    let row = load_report(db.clone(), &user, &path).await?;
    if !DECIDABLE_STATUSES.contains(&row.status.as_str()) {
        return Err(ApiError::bad_request(format!(
            "Cannot approve a report with status '{}'",
            row.status
        )));
    }
    let content = record_decision(row.content.clone(), "approved", &user, None);
    sqlx::query("UPDATE generated_reports SET status = 'approved', content = $2 WHERE id = $1")
        .bind(row.id)
        .bind(&content)
        .execute(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "report",
        Some(row.id),
        json!({"status": row.status}),
        json!({"status": "approved"}),
    )
    .await?;

    let mut value = report_json(&row, false);
    if let Some(map) = value.as_object_mut() {
        map.insert("status".to_string(), json!("approved"));
    }
    Ok(HttpResponse::Ok().json(value))
}

pub async fn reject_report(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_role(&APPROVER_ROLES)?;
    let row = load_report(db.clone(), &user, &path).await?;
    if !DECIDABLE_STATUSES.contains(&row.status.as_str()) {
        return Err(ApiError::bad_request(format!(
            "Cannot reject a report with status '{}'",
            row.status
        )));
    }

    let reason = body
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let content = record_decision(row.content.clone(), "rejected", &user, Some(&reason));
    sqlx::query("UPDATE generated_reports SET content = $2, status = 'rejected' WHERE id = $1")
        .bind(row.id)
        .bind(&content)
        .execute(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "report",
        Some(row.id),
        json!({"status": row.status}),
        json!({"status": "rejected", "reason": reason}),
    )
    .await?;

    let mut value = report_json(&row, false);
    if let Some(map) = value.as_object_mut() {
        map.insert("status".to_string(), json!("rejected"));
    }
    Ok(HttpResponse::Ok().json(value))
}

pub async fn update_report_status(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let row = load_report(db.clone(), &user, &path).await?;
    let requested = body
        .get("status")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::validation("status", "field required"))?
        .to_string();

    match requested.as_str() {
        "approved" | "rejected" => {
            return Err(ApiError::validation(
                "status",
                "use the approve or reject endpoint, so the decision is recorded",
            ));
        }
        "draft" | "submitted" | "under_review" => {}
        _ => {
            return Err(ApiError::validation(
                "status",
                "must be one of draft, submitted or under_review",
            ));
        }
    }
    if requested == row.status {
        return Ok(HttpResponse::Ok().json(json!({"id": row.id.to_string(), "status": requested})));
    }
    if !may_move(&row.status, &requested) {
        return Err(ApiError::bad_request(format!(
            "Cannot move a report from '{}' to '{}'",
            row.status, requested
        )));
    }
    if requested == "under_review" {
        user.require_role(&APPROVER_ROLES)?;
    }

    sqlx::query("UPDATE generated_reports SET status = $2 WHERE id = $1")
        .bind(row.id)
        .bind(&requested)
        .execute(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "report",
        Some(row.id),
        json!({"status": row.status}),
        json!({"status": requested}),
    )
    .await?;

    Ok(HttpResponse::Ok().json(json!({
        "id": row.id.to_string(),
        "status": requested,
    })))
}
