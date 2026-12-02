//! API keys for scripts and integrations. A key is shown once, when it is created. Only its hash is
//! kept. Keys are read-only, and a key can be revoked at any time.

use actix_web::{HttpRequest, HttpResponse, web};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::{AuthUser, api_key_hash};
use crate::error::{ApiError, ApiResult};
use crate::tx::Db;
use crate::util::iso_or_now;

#[derive(Deserialize)]
pub struct ApiKeyCreate {
    pub name: String,
}

#[derive(sqlx::FromRow)]
struct ApiKeyRow {
    id: Uuid,
    name: String,
    key_prefix: String,
    created_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}

fn key_json(row: &ApiKeyRow) -> Value {
    json!({
        "id": row.id.to_string(),
        "name": row.name,
        "key_prefix": row.key_prefix,
        "created_at": iso_or_now(row.created_at),
        "revoked_at": row.revoked_at.map(|t| iso_or_now(Some(t))),
        "revoked": row.revoked_at.is_some(),
    })
}

/// `POST /api/api-keys`: creates a key for the caller. The response is the only time the full key
/// is returned. It must be copied at once.
pub async fn create_key(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    body: web::Json<ApiKeyCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let name = body.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ApiError::validation(
            "name",
            "must be between 1 and 100 characters",
        ));
    }
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    // 256 bits from the operating system's random source, as two version-4 UUIDs.
    let secret = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let key = format!("tpt_{secret}");
    let prefix: String = key.chars().take(12).collect();
    let hash = api_key_hash(&key);

    let row: ApiKeyRow = sqlx::query_as(AssertSqlSafe(
        "INSERT INTO api_keys (user_id, organisation_id, name, key_prefix, key_hash) \
         VALUES ($1, $2, $3, $4, $5) RETURNING id, name, key_prefix, created_at, revoked_at",
    ))
    .bind(user.id)
    .bind(org)
    .bind(&name)
    .bind(&prefix)
    .bind(&hash)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "api_key",
        Some(row.id),
        json!({"name": name, "key_prefix": prefix}),
    )
    .await?;

    let mut body = key_json(&row);
    if let Some(map) = body.as_object_mut() {
        map.insert("key".to_string(), json!(key));
    }
    Ok(HttpResponse::Created().json(body))
}

/// `GET /api/api-keys`: the caller's keys, without the secret.
pub async fn list_keys(db: Db, user: AuthUser) -> ApiResult<HttpResponse> {
    let rows: Vec<ApiKeyRow> = sqlx::query_as(AssertSqlSafe(
        "SELECT id, name, key_prefix, created_at, revoked_at FROM api_keys \
         WHERE user_id = $1 ORDER BY created_at DESC",
    ))
    .bind(user.id)
    .fetch_all(&mut **db.conn().await)
    .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(key_json).collect::<Vec<_>>()))
}

/// `DELETE /api/api-keys/{id}`: revokes one of the caller's keys. The key stops working at once.
pub async fn revoke_key(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = crate::routes::common::parse_uuid(&path, "API key")?;
    let result = sqlx::query(
        "UPDATE api_keys SET revoked_at = NOW() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("API key not found"));
    }
    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_delete(
        &mut **db.conn().await,
        &ctx,
        "api_key",
        Some(id),
        json!({"id": id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}
