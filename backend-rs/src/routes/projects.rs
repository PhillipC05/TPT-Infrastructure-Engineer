use actix_web::{HttpRequest, HttpResponse, web};
use chrono::{Datelike, Duration, Utc};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{
    ProjectCreate, ProjectRow, ProjectUpdate, VersionRow, project_json, version_json,
};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{PROJECT_COLUMNS, fetch_project, fetch_project_any_state, parse_uuid};
use crate::tx::Db;
use crate::util::decimal_to_f64;

pub async fn list_projects(
    db: Db,
    user: AuthUser,
    query: web::Query<crate::dto::PaginationQuery>,
) -> ApiResult<HttpResponse> {
    let (skip, limit) = query.resolve(50, Some(200))?;
    let org = user.organisation_id;

    let pattern = query.like_pattern();

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE \
         AND ($2::text IS NULL OR name ILIKE $2 OR project_number ILIKE $2 OR client_name ILIKE $2)",
    )
    .bind(org)
    .bind(&pattern)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let sql = format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE \
         AND ($4::text IS NULL OR name ILIKE $4 OR project_number ILIKE $4 OR client_name ILIKE $4) \
         ORDER BY updated_at DESC OFFSET $2 LIMIT $3"
    );
    let rows = sqlx::query_as::<_, ProjectRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(skip)
        .bind(limit)
        .bind(&pattern)
        .fetch_all(&mut **db.conn().await)
        .await?;

    Ok(HttpResponse::Ok()
        .insert_header(("X-Total-Count", total.0.to_string()))
        .json(rows.iter().map(project_json).collect::<Vec<_>>()))
}

pub async fn create_project(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    body: web::Json<ProjectCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let client_name = match body.client_id {
        Some(cid) => Some(
            crate::routes::parties::resolve_client(&mut **db.conn().await, cid, Some(org)).await?,
        ),
        None => body.client_name.clone(),
    };

    let sql = format!(
        "INSERT INTO projects (organisation_id, created_by, name, description, project_number, \
         client_name, client_id, country_code, start_date, end_date, budget, latitude, longitude) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) RETURNING {PROJECT_COLUMNS}"
    );
    let project = sqlx::query_as::<_, ProjectRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(user.id)
        .bind(&body.name)
        .bind(&body.description)
        .bind(&body.project_number)
        .bind(&client_name)
        .bind(body.client_id)
        .bind(&body.country_code)
        .bind(body.start_date)
        .bind(body.end_date)
        .bind(body.budget)
        .bind(body.latitude)
        .bind(body.longitude)
        .fetch_one(&mut **db.conn().await)
        .await?;

    sqlx::query(
        "INSERT INTO project_versions (project_id, version_number, name, description, snapshot, created_by) \
         VALUES ($1, 1, 'Initial Version', 'Project created', $2, $3)",
    )
    .bind(project.id)
    .bind(json!({
        "name": project.name,
        "description": project.description,
        "status": project.status,
    }))
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "project",
        Some(project.id),
        body.audit_json(),
    )
    .await?;

    crate::webhooks::emit(
        &db,
        user.organisation_id,
        "project.created",
        project_json(&project),
    )
    .await?;
    Ok(HttpResponse::Created().json(project_json(&project)))
}

pub async fn get_project(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = parse_uuid(&path, "Project")?;
    let project = fetch_project(&mut **db.conn().await, id, user.organisation_id).await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_access(&mut **db.conn().await, &ctx, "project", Some(id)).await?;

    Ok(HttpResponse::Ok().json(project_json(&project)))
}

pub async fn update_project(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<ProjectUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let id = parse_uuid(&path, "Project")?;
    // Only a restore (is_archived = false) may touch an archived project.
    let existing =
        fetch_project_any_state(&mut **db.conn().await, id, user.organisation_id).await?;
    if existing.is_archived && body.is_archived != Some(false) {
        return Err(ApiError::not_found("Project not found"));
    }

    let old_values = json!({
        "name": existing.name,
        "description": existing.description,
        "status": existing.status,
        "budget": existing.budget.map(decimal_to_f64),
    });

    let linked_client = match body.client_id {
        Some(cid) => Some(
            crate::routes::parties::resolve_client(
                &mut **db.conn().await,
                cid,
                user.organisation_id,
            )
            .await?,
        ),
        None => None,
    };

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE projects SET ");
    {
        let mut sep = qb.separated(", ");
        if let Some(ref v) = body.name {
            sep.push("name = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.description {
            sep.push("description = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.project_number {
            sep.push("project_number = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.status {
            sep.push("status = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = linked_client {
            sep.push("client_name = ");
            sep.push_bind_unseparated(v);
            sep.push("client_id = ");
            sep.push_bind_unseparated(body.client_id);
        } else if let Some(ref v) = body.client_name {
            // A free-text name replaces any linked client.
            sep.push("client_name = ");
            sep.push_bind_unseparated(v);
            sep.push("client_id = NULL");
        }
        if let Some(ref v) = body.country_code {
            sep.push("country_code = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.start_date {
            sep.push("start_date = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.end_date {
            sep.push("end_date = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.budget {
            sep.push("budget = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.latitude {
            sep.push("latitude = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.longitude {
            sep.push("longitude = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.is_archived {
            sep.push("is_archived = ");
            sep.push_bind_unseparated(v);
        }
    }
    qb.push(" WHERE id = ");
    qb.push_bind(id);
    qb.push(" RETURNING ");
    qb.push(PROJECT_COLUMNS);

    let project = qb
        .build_query_as::<ProjectRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;

    // Version N is the project as it stands after the Nth change, so the snapshot is the saved state.
    let new_values = json!({
        "name": project.name,
        "description": project.description,
        "status": project.status,
        "budget": project.budget.map(decimal_to_f64),
    });
    let last: (Option<i32>,) =
        sqlx::query_as("SELECT MAX(version_number) FROM project_versions WHERE project_id = $1")
            .bind(id)
            .fetch_one(&mut **db.conn().await)
            .await?;
    let next_num = last.0.map(|n| n + 1).unwrap_or(2);

    sqlx::query(
        "INSERT INTO project_versions (project_id, version_number, name, snapshot, created_by) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(next_num)
    .bind(format!("Version {next_num}"))
    .bind(new_values.clone())
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "project",
        Some(id),
        old_values,
        body.audit_json(),
    )
    .await?;

    crate::webhooks::emit(
        &db,
        user.organisation_id,
        "project.updated",
        project_json(&project),
    )
    .await?;
    Ok(HttpResponse::Ok().json(project_json(&project)))
}

pub async fn delete_project(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = parse_uuid(&path, "Project")?;
    let project = fetch_project(&mut **db.conn().await, id, user.organisation_id).await?;

    sqlx::query("UPDATE projects SET is_archived = TRUE WHERE id = $1")
        .bind(id)
        .execute(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_delete(
        &mut **db.conn().await,
        &ctx,
        "project",
        Some(id),
        json!({"name": project.name}),
    )
    .await?;

    Ok(HttpResponse::NoContent().finish())
}

pub async fn list_versions(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = parse_uuid(&path, "Project")?;
    fetch_project(&mut **db.conn().await, id, user.organisation_id).await?;

    let rows = sqlx::query_as::<_, VersionRow>(
        "SELECT id, project_id, version_number, snapshot, created_at FROM project_versions \
         WHERE project_id = $1 ORDER BY created_at DESC",
    )
    .bind(id)
    .fetch_all(&mut **db.conn().await)
    .await?;

    Ok(HttpResponse::Ok().json(rows.iter().map(version_json).collect::<Vec<_>>()))
}

pub async fn stats(db: Db, user: AuthUser) -> ApiResult<HttpResponse> {
    let org = user.organisation_id;

    let total_projects: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let active_projects: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE AND status = 'active'",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let total_budget: (Decimal,) = sqlx::query_as(
        "SELECT COALESCE(SUM(budget), 0) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let recent_activity_count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM project_comments WHERE project_id IN (\
            SELECT id FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
            AND COALESCE(is_archived, FALSE) = FALSE)",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let draft: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND status = 'draft' AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let completed: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND status = 'completed' AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    // One statement per helper: each `db.conn()` guard must be released before the next is taken.
    let cost = cost_breakdown(&mut **db.conn().await, org).await?;
    let trades = trade_breakdown(&mut **db.conn().await, org).await?;
    let progress = project_progress(&mut **db.conn().await, org).await?;

    // Reports waiting for a decision, and active accounts in the organisation.
    let pending_approvals: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM generated_reports WHERE organisation_id IS NOT DISTINCT FROM $1 AND status IN ('submitted', 'under_review')",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;
    let team_members: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users WHERE organisation_id IS NOT DISTINCT FROM $1 AND COALESCE(is_active, TRUE) = TRUE",
    )
    .bind(org)
    .fetch_one(&mut **db.conn().await)
    .await?;

    Ok(HttpResponse::Ok().json(json!({
        "pending_approvals": pending_approvals.0,
        "team_members": team_members.0,
        "total_projects": total_projects.0,
        "active_projects": active_projects.0,
        "total_budget": decimal_to_f64(total_budget.0),
        "recent_activity_count": recent_activity_count.0,
        "status_breakdown": {
            "draft": draft.0,
            "active": active_projects.0,
            "completed": completed.0,
        },
        "cost_breakdown": cost,
        "trade_breakdown": trades,
        "project_progress": progress,
    })))
}

async fn cost_breakdown(conn: &mut sqlx::PgConnection, org: Option<Uuid>) -> ApiResult<Vec<Value>> {
    let now = Utc::now();
    let mut months = Vec::new();
    for i in (0..=5).rev() {
        let d = now - Duration::days(30 * i);
        let label = d.format("%b").to_string();
        let sum: (Decimal,) = sqlx::query_as(
            "SELECT COALESCE(SUM(budget), 0) FROM projects \
             WHERE organisation_id IS NOT DISTINCT FROM $1 AND COALESCE(is_archived, FALSE) = FALSE \
             AND EXTRACT(YEAR FROM created_at) = $2 AND EXTRACT(MONTH FROM created_at) = $3",
        )
        .bind(org)
        .bind(d.year())
        .bind(d.month() as i32)
        .fetch_one(&mut *conn)
        .await?;
        // No invoices are recorded, so "actual" is the purchase-order value raised that month:
        // the committed spend the system knows about.
        let committed: (Decimal,) = sqlx::query_as(
            "SELECT COALESCE(SUM(total_value), 0) FROM purchase_orders \
             WHERE organisation_id IS NOT DISTINCT FROM $1 \
             AND EXTRACT(YEAR FROM created_at) = $2 AND EXTRACT(MONTH FROM created_at) = $3",
        )
        .bind(org)
        .bind(d.year())
        .bind(d.month() as i32)
        .fetch_one(&mut *conn)
        .await?;
        months.push(json!({
            "month": label,
            "actual": decimal_to_f64(committed.0),
            "budget": decimal_to_f64(sum.0),
        }));
    }
    Ok(months)
}

async fn trade_breakdown(conn: &mut sqlx::PgConnection, org: Option<Uuid>) -> ApiResult<Value> {
    #[derive(sqlx::FromRow)]
    struct CategoryCount {
        category: String,
        count: i64,
    }

    let categories = sqlx::query_as::<_, CategoryCount>(
        "SELECT category, COUNT(id) AS count FROM materials \
         WHERE organisation_id IS NOT DISTINCT FROM $1 AND COALESCE(is_archived, FALSE) = FALSE \
         GROUP BY category LIMIT 5",
    )
    .bind(org)
    .fetch_all(&mut *conn)
    .await?;

    // No materials yet: there is no breakdown to show. Invented shares would look like data.
    if categories.is_empty() {
        return Ok(json!([]));
    }

    let colors = ["#3b82f6", "#10b981", "#f59e0b", "#ef4444", "#8b5cf6"];
    let total: i64 = categories.iter().map(|c| c.count).sum::<i64>().max(1);
    Ok(Value::Array(
        categories
            .iter()
            .enumerate()
            .map(|(i, c)| {
                json!({
                    "name": c.category,
                    "value": ((c.count as f64 / total as f64) * 100.0).round() as i64,
                    "color": colors[i % colors.len()],
                })
            })
            .collect(),
    ))
}

async fn project_progress(conn: &mut sqlx::PgConnection, org: Option<Uuid>) -> ApiResult<Value> {
    // Each stage shows how many active projects are in it, out of all active projects. The old
    // figure (count × 25) was not a measurement.
    let stages = [
        ("Design", "design"),
        ("Procurement", "procurement"),
        ("Construction", "construction"),
        ("Testing", "testing"),
    ];
    let active: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(org)
    .fetch_one(&mut *conn)
    .await?;
    let mut result = Vec::new();
    for (label, status) in stages {
        let count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM projects WHERE organisation_id IS NOT DISTINCT FROM $1 AND status = $2 AND COALESCE(is_archived, FALSE) = FALSE",
        )
        .bind(org)
        .bind(status)
        .fetch_one(&mut *conn)
        .await?;
        result.push(json!({
            "name": label,
            "completed": count.0,
            "total": active.0,
        }));
    }
    Ok(Value::Array(result))
}

/// Shared helper for other route modules that need a paginated count.
pub fn total_header(total: i64) -> (String, String) {
    ("X-Total-Count".to_string(), total.to_string())
}

/// `POST /api/projects/{id}/versions/{version_number}/restore`. Puts back the name, description,
/// status and budget a version saved. That is a new change: it gets its own version row and audit
/// entry, so the history keeps every step.
pub async fn restore_version(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, i32)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, version_number) = path.into_inner();
    let id = parse_uuid(&project_path, "Project")?;
    let existing = fetch_project(&mut **db.conn().await, id, user.organisation_id).await?;

    let snapshot: (Value,) = sqlx::query_as(
        "SELECT snapshot FROM project_versions WHERE project_id = $1 AND version_number = $2",
    )
    .bind(id)
    .bind(version_number)
    .fetch_optional(&mut **db.conn().await)
    .await?
    .ok_or_else(|| ApiError::not_found("Version not found"))?;
    let data = snapshot.0;

    let name = data
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| ApiError::unprocessable("This version has no project name to restore"))?
        .to_string();
    let description = data
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_string);
    let status = data
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("draft")
        .to_string();
    let budget = data
        .get("budget")
        .and_then(Value::as_f64)
        .and_then(rust_decimal::Decimal::from_f64_retain);

    let old_values = json!({
        "name": existing.name,
        "description": existing.description,
        "status": existing.status,
        "budget": existing.budget.map(decimal_to_f64),
    });

    let project = sqlx::query_as::<_, ProjectRow>(AssertSqlSafe(format!(
        "UPDATE projects SET name = $2, description = $3, status = $4, budget = $5 \
         WHERE id = $1 RETURNING {PROJECT_COLUMNS}"
    )))
    .bind(id)
    .bind(&name)
    .bind(&description)
    .bind(&status)
    .bind(budget)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let new_values = json!({
        "name": project.name,
        "description": project.description,
        "status": project.status,
        "budget": project.budget.map(decimal_to_f64),
    });
    let last: (Option<i32>,) =
        sqlx::query_as("SELECT MAX(version_number) FROM project_versions WHERE project_id = $1")
            .bind(id)
            .fetch_one(&mut **db.conn().await)
            .await?;
    let next_num = last.0.map(|n| n + 1).unwrap_or(2);
    sqlx::query(
        "INSERT INTO project_versions (project_id, version_number, name, snapshot, created_by) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(next_num)
    .bind(format!("Restored from version {version_number}"))
    .bind(new_values.clone())
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "project",
        Some(id),
        old_values,
        json!({"restored_from_version": version_number, "state": new_values}),
    )
    .await?;

    Ok(HttpResponse::Ok().json(project_json(&project)))
}
