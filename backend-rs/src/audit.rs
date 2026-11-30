use actix_web::HttpRequest;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;

#[derive(Debug, Clone, Default)]
pub struct AuditContext {
    pub user_id: Option<Uuid>,
    pub organisation_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

impl AuditContext {
    pub fn from_request(req: &HttpRequest, user: Option<&AuthUser>) -> Self {
        let ip_address = req
            .peer_addr()
            .map(|addr| addr.ip().to_string())
            .filter(|ip| !ip.is_empty());
        let user_agent = req
            .headers()
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_string());

        Self {
            user_id: user.map(|u| u.id),
            organisation_id: user.and_then(|u| u.organisation_id),
            ip_address,
            user_agent,
        }
    }
}

pub async fn record(
    conn: &mut sqlx::PgConnection,
    ctx: &AuditContext,
    action: &str,
    entity_type: Option<&str>,
    entity_id: Option<Uuid>,
    old_values: Option<Value>,
    new_values: Option<Value>,
) -> ApiResult<()> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs
            (user_id, organisation_id, action, entity_type, entity_id,
             old_values, new_values, ip_address, user_agent)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::inet, $9)
        "#,
    )
    .bind(ctx.user_id)
    .bind(ctx.organisation_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(old_values)
    .bind(new_values)
    .bind(ctx.ip_address.clone())
    .bind(ctx.user_agent.clone())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn log_create(
    conn: &mut sqlx::PgConnection,
    ctx: &AuditContext,
    entity_type: &str,
    entity_id: Option<Uuid>,
    new_values: Value,
) -> ApiResult<()> {
    record(
        conn,
        ctx,
        "create",
        Some(entity_type),
        entity_id,
        None,
        Some(new_values),
    )
    .await
}

pub async fn log_update(
    conn: &mut sqlx::PgConnection,
    ctx: &AuditContext,
    entity_type: &str,
    entity_id: Option<Uuid>,
    old_values: Value,
    new_values: Value,
) -> ApiResult<()> {
    record(
        conn,
        ctx,
        "update",
        Some(entity_type),
        entity_id,
        Some(old_values),
        Some(new_values),
    )
    .await
}

pub async fn log_delete(
    conn: &mut sqlx::PgConnection,
    ctx: &AuditContext,
    entity_type: &str,
    entity_id: Option<Uuid>,
    old_values: Value,
) -> ApiResult<()> {
    record(
        conn,
        ctx,
        "delete",
        Some(entity_type),
        entity_id,
        Some(old_values),
        None,
    )
    .await
}

pub async fn log_access(
    conn: &mut sqlx::PgConnection,
    ctx: &AuditContext,
    entity_type: &str,
    entity_id: Option<Uuid>,
) -> ApiResult<()> {
    record(
        conn,
        ctx,
        "access",
        Some(entity_type),
        entity_id,
        None,
        None,
    )
    .await
}
