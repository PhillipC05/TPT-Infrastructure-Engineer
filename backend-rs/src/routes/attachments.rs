use actix_web::{HttpRequest, HttpResponse, web};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{AttachmentRow, attachment_json};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::fetch_project;
use crate::state::AppState;
use crate::tx::Db;
use crate::upload::{
    MAX_UPLOAD_BYTES, check_content, check_extension, check_mime, extension_of, read_form,
};

/// `description` is a query parameter on this endpoint (as in the Python backend), not a form field.
#[derive(Deserialize)]
struct DescriptionQuery {
    description: Option<String>,
}

const ATTACHMENT_COLUMNS: &str = "id, filename, original_filename, file_size, mime_type, \
    description, uploaded_by, created_at";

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

pub async fn list_attachments(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let project = project_for(db.clone(), &path, &user).await?;
    let rows = sqlx::query_as::<_, AttachmentRow>(AssertSqlSafe(format!(
        "SELECT {ATTACHMENT_COLUMNS} FROM project_attachments \
         WHERE project_id = $1 AND COALESCE(is_archived, FALSE) = FALSE \
         ORDER BY created_at DESC"
    )))
    .bind(project.id)
    .fetch_all(&mut **db.conn().await)
    .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(attachment_json).collect::<Vec<_>>()))
}

/// `POST /api/projects/{id}/attachments` — multipart with a `file` part and optional `description`.
///
/// Order of checks mirrors the Python backend: project access, size, extension, content type,
/// content scan. Only after all pass is the file written and its row inserted.
pub async fn upload_attachment(
    req: HttpRequest,
    state: web::Data<AppState>,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    payload: web::Payload,
) -> ApiResult<HttpResponse> {
    let project = project_for(db.clone(), &path, &user).await?;

    let content_type = req
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let form = read_form(payload, &content_type, "file", MAX_UPLOAD_BYTES).await?;
    let file = form
        .file
        .ok_or_else(|| ApiError::unprocessable("file is required"))?;

    check_extension(&file.filename)?;
    check_mime(file.content_type.as_deref())?;
    check_content(file.content_type.as_deref(), &file.bytes)?;

    let ext = extension_of(&file.filename);
    let stored_filename = if ext.is_empty() {
        Uuid::new_v4().to_string()
    } else {
        format!("{}.{ext}", Uuid::new_v4())
    };
    let file_hash: String = Sha256::digest(&file.bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let file_size = file.bytes.len() as i64;
    // VARCHAR(255) in the schema; an over-long client name would otherwise fail the insert.
    let original_filename: String = file.filename.chars().take(255).collect();
    let description = web::Query::<DescriptionQuery>::from_query(req.query_string())
        .ok()
        .and_then(|q| q.into_inner().description);

    let upload_dir = state.config.upload_dir.join("attachments");
    tokio::fs::create_dir_all(&upload_dir)
        .await
        .map_err(|e| ApiError::internal(format!("upload directory unavailable: {e}")))?;
    let path_on_disk = upload_dir.join(&stored_filename);
    tokio::fs::write(&path_on_disk, &file.bytes)
        .await
        .map_err(|e| ApiError::internal(format!("failed to store upload: {e}")))?;

    let inserted = sqlx::query_as::<_, AttachmentRow>(AssertSqlSafe(format!(
        "INSERT INTO project_attachments \
         (project_id, uploaded_by, filename, original_filename, file_size, mime_type, file_hash, description) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {ATTACHMENT_COLUMNS}"
    )))
    .bind(project.id)
    .bind(user.id)
    .bind(&stored_filename)
    .bind(&original_filename)
    .bind(file_size)
    .bind(file.content_type.as_deref())
    .bind(&file_hash)
    .bind(description)
    .fetch_one(&mut **db.conn().await)
    .await;

    let row = match inserted {
        Ok(row) => row,
        Err(e) => {
            // Don't leave an orphan file behind when the row was not recorded.
            let _ = tokio::fs::remove_file(&path_on_disk).await;
            return Err(e.into());
        }
    };

    let ctx = AuditContext::from_request(&req, Some(&user));
    if let Err(e) = audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "attachment",
        Some(row.id),
        json!({
            "filename": original_filename,
            "size": file_size,
            "mime_type": file.content_type,
            "project_id": project.id.to_string(),
        }),
    )
    .await
    {
        tracing::warn!(error = ?e, "attachment audit write failed");
    }

    let project_id = project.id.to_string();
    let payload = json!({
        "type": "file_uploaded",
        "attachment_id": row.id.to_string(),
        "filename": original_filename,
        "user_id": user.id.to_string(),
        "user_name": user.full_name(),
    });
    let ws_state = state.clone();
    db.on_commit(move || ws_state.ws.broadcast(&project_id, &payload, None));

    Ok(HttpResponse::Created().json(attachment_json(&row)))
}
