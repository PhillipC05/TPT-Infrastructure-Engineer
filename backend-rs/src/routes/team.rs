//! Team members of the caller's organisation: list (for pickers and the Team screen) and
//! owner-only role and active-state changes.

use actix_web::{HttpRequest, HttpResponse, web};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{PaginationQuery, UserRow, user_json};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{USER_COLUMNS, parse_uuid};
use crate::tx::Db;

const ROLES: [&str; 8] = [
    "owner",
    "engineer",
    "surveyor",
    "project_manager",
    "draftsman",
    "contractor",
    "supplier",
    "viewer",
];

fn is_owner(user: &AuthUser) -> bool {
    user.role.eq_ignore_ascii_case("owner")
}

fn team_json(row: &UserRow) -> Value {
    let mut value = user_json(row);
    if let Some(map) = value.as_object_mut() {
        map.insert("is_active".into(), json!(row.is_active));
    }
    value
}

pub async fn list_team(
    db: Db,
    user: AuthUser,
    query: web::Query<PaginationQuery>,
) -> ApiResult<HttpResponse> {
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;
    let (skip, limit) = query.resolve(50, Some(200))?;
    let pattern = query.like_pattern();

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users WHERE organisation_id = $1 \
         AND ($2::text IS NULL OR first_name ILIKE $2 OR last_name ILIKE $2 OR email ILIKE $2 \
              OR (first_name || ' ' || last_name) ILIKE $2)",
    )
    .bind(org)
    .bind(&pattern)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let sql = format!(
        "SELECT {USER_COLUMNS} FROM users WHERE organisation_id = $1 \
         AND ($2::text IS NULL OR first_name ILIKE $2 OR last_name ILIKE $2 OR email ILIKE $2 \
              OR (first_name || ' ' || last_name) ILIKE $2) \
         ORDER BY lower(first_name), lower(last_name) OFFSET $3 LIMIT $4"
    );
    let rows = sqlx::query_as::<_, UserRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(&pattern)
        .bind(skip)
        .bind(limit)
        .fetch_all(&mut **db.conn().await)
        .await?;

    Ok(HttpResponse::Ok()
        .insert_header(("X-Total-Count", total.0.to_string()))
        .json(rows.iter().map(team_json).collect::<Vec<_>>()))
}

#[derive(Debug, Deserialize)]
pub struct TeamUpdate {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

pub async fn update_member(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<TeamUpdate>,
) -> ApiResult<HttpResponse> {
    if !is_owner(&user) {
        return Err(ApiError::forbidden("Only an owner can change team members"));
    }
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;
    let id = parse_uuid(&path, "User")?;

    let role = match body.role.as_deref() {
        Some(r) => {
            let r = r.trim().to_lowercase();
            if !ROLES.contains(&r.as_str()) {
                return Err(ApiError::validation("role", "value is not a valid role"));
            }
            Some(r)
        }
        None => None,
    };

    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1 AND organisation_id = $2");
    let before = sqlx::query_as::<_, UserRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(org)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("User not found"))?;

    // An organisation must keep at least one active owner.
    let demoting = before.role.eq_ignore_ascii_case("owner")
        && (role.as_deref().is_some_and(|r| r != "owner") || body.is_active == Some(false));
    if demoting {
        let owners: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM users WHERE organisation_id = $1 AND role::text = 'owner' \
             AND COALESCE(is_active, TRUE) = TRUE AND id <> $2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(&mut **db.conn().await)
        .await?;
        if owners.0 == 0 {
            return Err(ApiError::bad_request(
                "The organisation must keep at least one active owner",
            ));
        }
    }

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE users SET updated_at = NOW()");
    if let Some(ref r) = role {
        qb.push(", role = ")
            .push_bind(r.clone())
            .push("::user_role");
    }
    if let Some(active) = body.is_active {
        qb.push(", is_active = ").push_bind(active);
    }
    qb.push(" WHERE id = ").push_bind(id);
    qb.push(" AND organisation_id = ").push_bind(org);
    qb.push(" RETURNING ").push(USER_COLUMNS);

    let row = qb
        .build_query_as::<UserRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "user",
        Some(row.id),
        json!({"role": before.role, "is_active": before.is_active}),
        json!({"role": row.role, "is_active": row.is_active}),
    )
    .await?;

    Ok(HttpResponse::Ok().json(team_json(&row)))
}

#[allow(dead_code)]
fn _unused_uuid() -> Uuid {
    Uuid::nil()
}
