use actix_web::{HttpResponse, web};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::routes::projects::total_header;
use crate::tx::Db;
use crate::util::{iso_opt, pagination};

#[derive(Deserialize)]
pub struct ActivityQuery {
    pub skip: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct AuditRow {
    id: i64,
    action: String,
    entity_type: Option<String>,
    entity_id: Option<Uuid>,
    user_id: Option<Uuid>,
    old_values: Option<Value>,
    new_values: Option<Value>,
    created_at: Option<DateTime<Utc>>,
    ip_address: Option<String>,
}

/// `GET /api/activity` — organisation-wide audit feed, newest first, `X-Total-Count` header.
pub async fn activity_feed(
    db: Db,
    user: AuthUser,
    query: web::Query<ActivityQuery>,
) -> ApiResult<HttpResponse> {
    let (skip, limit) = pagination(query.skip, query.limit, 200);

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_logs WHERE organisation_id IS NOT DISTINCT FROM $1",
    )
    .bind(user.organisation_id)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let rows = sqlx::query_as::<_, AuditRow>(
        "SELECT id, action, entity_type, entity_id, user_id, old_values, new_values, created_at, \
                host(ip_address) AS ip_address \
         FROM audit_logs \
         WHERE organisation_id IS NOT DISTINCT FROM $1 \
         ORDER BY created_at DESC NULLS LAST \
         OFFSET $2 LIMIT $3",
    )
    .bind(user.organisation_id)
    .bind(skip)
    .bind(limit)
    .fetch_all(&mut **db.conn().await)
    .await?;

    let feed: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id.to_string(),
                "action": r.action,
                "entity_type": r.entity_type,
                "entity_id": r.entity_id.map(|v| v.to_string()),
                "user_id": r.user_id.map(|v| v.to_string()),
                "old_values": r.old_values,
                "new_values": r.new_values,
                "created_at": iso_opt(r.created_at),
                "ip_address": r.ip_address,
            })
        })
        .collect();

    let (name, value) = total_header(total.0);
    Ok(HttpResponse::Ok().insert_header((name, value)).json(feed))
}
