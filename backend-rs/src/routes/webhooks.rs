//! Webhook subscriptions. The signing secret is shown once, when the subscription is created.

use actix_web::{HttpRequest, HttpResponse, web};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::routes::common::parse_uuid;
use crate::tx::Db;
use crate::util::iso_or_now;
use crate::webhooks::{EVENTS, validate_url};

#[derive(Deserialize)]
pub struct WebhookCreate {
    pub url: String,
    pub events: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct WebhookRow {
    id: Uuid,
    url: String,
    events: Vec<String>,
    created_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}

fn webhook_json(row: &WebhookRow) -> Value {
    json!({
        "id": row.id.to_string(),
        "url": row.url,
        "events": row.events,
        "created_at": iso_or_now(row.created_at),
        "revoked": row.revoked_at.is_some(),
    })
}

/// `POST /api/webhooks`: subscribes a https URL to events. The response carries the signing secret,
/// and this is the only time it is returned.
pub async fn create_webhook(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    body: web::Json<WebhookCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    validate_url(&body.url)?;
    if body.events.is_empty() {
        return Err(ApiError::validation("events", "name at least one event"));
    }
    if let Some(bad) = body.events.iter().find(|e| !EVENTS.contains(&e.as_str())) {
        return Err(ApiError::validation(
            "events",
            format!("unknown event '{bad}'. Allowed: {}", EVENTS.join(", ")),
        ));
    }
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let secret = format!(
        "whsec_{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    let sealed = crate::webhooks::seal(&secret).map_err(ApiError::internal)?;
    let row: WebhookRow = sqlx::query_as(AssertSqlSafe(
        "INSERT INTO webhooks (organisation_id, created_by, url, events, secret, secret_enc)          VALUES ($1, $2, $3, $4, '', $5) RETURNING id, url, events, created_at, revoked_at",
    ))
    .bind(org)
    .bind(user.id)
    .bind(&body.url)
    .bind(&body.events)
    .bind(&sealed)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "webhook",
        Some(row.id),
        json!({"url": row.url, "events": row.events}),
    )
    .await?;

    let mut out = webhook_json(&row);
    if let Some(map) = out.as_object_mut() {
        map.insert("secret".to_string(), json!(secret));
    }
    Ok(HttpResponse::Created().json(out))
}

/// `GET /api/webhooks`: the organisation's subscriptions, without their secrets.
pub async fn list_webhooks(db: Db, user: AuthUser) -> ApiResult<HttpResponse> {
    let rows: Vec<WebhookRow> = sqlx::query_as(AssertSqlSafe(
        "SELECT id, url, events, created_at, revoked_at FROM webhooks \
         WHERE organisation_id IS NOT DISTINCT FROM $1 ORDER BY created_at DESC",
    ))
    .bind(user.organisation_id)
    .fetch_all(&mut **db.conn().await)
    .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(webhook_json).collect::<Vec<_>>()))
}

/// `DELETE /api/webhooks/{id}`: stops deliveries to a subscription at once.
pub async fn revoke_webhook(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = parse_uuid(&path, "Webhook")?;
    let result = sqlx::query(
        "UPDATE webhooks SET revoked_at = NOW() WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2 AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(user.organisation_id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Webhook not found"));
    }
    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_delete(
        &mut **db.conn().await,
        &ctx,
        "webhook",
        Some(id),
        json!({"id": id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}
