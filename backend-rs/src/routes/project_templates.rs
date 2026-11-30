//! Project templates: built-in (system) templates plus each organisation's own, and creating a
//! project (with its starter tasks and estimate lines) from one.
//!
//! System templates have no organisation and are read-only. Organisation templates are archived,
//! not hard-deleted, like the other master data.

use actix_web::{HttpRequest, HttpResponse, web};
use chrono::{Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{
    FromTemplate, ProjectRow, SaveAsTemplate, TemplateCreate, TemplateRow, TemplateUpdate,
    like_pattern, project_json, template_json,
};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{PROJECT_COLUMNS, estimate_rows, fetch_project, parse_uuid, task_rows};
use crate::routes::parties::resolve_client;
use crate::state::AppState;
use crate::template_catalogue;
use crate::tx::Db;
use crate::util::{round_money, value_to_decimal};

const TEMPLATE_COLUMNS: &str = "id, slug, name, sector, category, description, design_template, payload, is_system, \
created_at, updated_at";

#[derive(Debug, Deserialize)]
pub struct TemplateQuery {
    #[serde(default)]
    skip: Option<i64>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    sector: Option<String>,
}

fn org_of(user: &AuthUser) -> ApiResult<Uuid> {
    user.organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))
}

/// A template the caller may see: a built-in one, or one of their organisation's.
async fn fetch_visible(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    org: Uuid,
) -> ApiResult<TemplateRow> {
    let sql = format!(
        "SELECT {TEMPLATE_COLUMNS} FROM project_templates WHERE id = $1 \
         AND (is_system OR organisation_id = $2) AND COALESCE(is_archived, FALSE) = FALSE"
    );
    sqlx::query_as::<_, TemplateRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(org)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("Template not found"))
}

pub async fn list_templates(
    db: Db,
    state: web::Data<AppState>,
    user: AuthUser,
    query: web::Query<TemplateQuery>,
) -> ApiResult<HttpResponse> {
    let org = org_of(&user)?;
    let skip = query.skip.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(100).clamp(0, 200);
    if !(0..=500).contains(&limit) {
        return Err(ApiError::validation(
            "limit",
            "ensure this value is between 0 and 500",
        ));
    }
    let pattern = like_pattern(query.q.as_deref());
    let sector = query.sector.as_deref().filter(|s| !s.is_empty());

    // The built-in templates are loaded at start-up. Restore them if they have gone, for example
    // after a database reset, so the picker is never empty.
    let system: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM project_templates WHERE is_system")
        .fetch_one(&mut **db.conn().await)
        .await?;
    if system.0 == 0 {
        template_catalogue::ensure_system_templates(&state.pool).await?;
    }

    let filter = "(is_system OR organisation_id = $1) AND COALESCE(is_archived, FALSE) = FALSE \
         AND ($2::text IS NULL OR name ILIKE $2 OR category ILIKE $2 OR description ILIKE $2) \
         AND ($3::text IS NULL OR sector = $3)";

    let total: (i64,) = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM project_templates WHERE {filter}"
    )))
    .bind(org)
    .bind(&pattern)
    .bind(sector)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let sql = format!(
        "SELECT {TEMPLATE_COLUMNS} FROM project_templates WHERE {filter} \
         ORDER BY is_system, sector, name OFFSET $4 LIMIT $5"
    );
    let rows = sqlx::query_as::<_, TemplateRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(&pattern)
        .bind(sector)
        .bind(skip)
        .bind(limit)
        .fetch_all(&mut **db.conn().await)
        .await?;

    Ok(HttpResponse::Ok()
        .insert_header(("X-Total-Count", total.0.to_string()))
        .json(rows.iter().map(template_json).collect::<Vec<_>>()))
}

pub async fn get_template(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = parse_uuid(&path, "Template")?;
    let org = org_of(&user)?;
    let row = fetch_visible(&mut **db.conn().await, id, org).await?;
    Ok(HttpResponse::Ok().json(template_json(&row)))
}

pub async fn create_template(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    body: web::Json<TemplateCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let org = org_of(&user)?;
    let sql = format!(
        "INSERT INTO project_templates (organisation_id, name, sector, category, description, \
         design_template, payload, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         RETURNING {TEMPLATE_COLUMNS}"
    );
    let row = sqlx::query_as::<_, TemplateRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(body.name.trim())
        .bind(body.sector.as_deref().unwrap_or("General"))
        .bind(&body.category)
        .bind(&body.description)
        .bind(&body.design_template)
        .bind(body.payload.clone().unwrap_or_else(|| json!({})))
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "project_template",
        Some(row.id),
        json!({"name": row.name, "sector": row.sector}),
    )
    .await?;
    Ok(HttpResponse::Created().json(template_json(&row)))
}

/// Own (organisation) templates only. Built-in ones are read-only: copy them instead.
async fn fetch_own(conn: &mut sqlx::PgConnection, id: Uuid, org: Uuid) -> ApiResult<TemplateRow> {
    let row = fetch_visible(&mut *conn, id, org).await?;
    if row.is_system {
        return Err(ApiError::forbidden(
            "Built-in templates cannot be changed. Save a copy as your own template instead.",
        ));
    }
    Ok(row)
}

pub async fn update_template(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<TemplateUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let id = parse_uuid(&path, "Template")?;
    let org = org_of(&user)?;
    let before = fetch_own(&mut **db.conn().await, id, org).await?;

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "UPDATE project_templates SET updated_at = NOW()",
    );
    if let Some(ref v) = body.name {
        qb.push(", name = ").push_bind(v.trim().to_string());
    }
    if let Some(ref v) = body.sector {
        qb.push(", sector = ").push_bind(v);
    }
    if let Some(ref v) = body.category {
        qb.push(", category = ").push_bind(v);
    }
    if let Some(ref v) = body.description {
        qb.push(", description = ").push_bind(v);
    }
    if let Some(ref v) = body.design_template {
        qb.push(", design_template = ").push_bind(v);
    }
    if let Some(ref v) = body.payload {
        qb.push(", payload = ").push_bind(v);
    }
    qb.push(" WHERE id = ").push_bind(id);
    qb.push(" AND organisation_id = ").push_bind(org);
    qb.push(" RETURNING ").push(TEMPLATE_COLUMNS);
    let row = qb
        .build_query_as::<TemplateRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "project_template",
        Some(id),
        json!({"name": before.name, "sector": before.sector}),
        json!({"name": row.name, "sector": row.sector}),
    )
    .await?;
    Ok(HttpResponse::Ok().json(template_json(&row)))
}

pub async fn delete_template(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = parse_uuid(&path, "Template")?;
    let org = org_of(&user)?;
    let before = fetch_own(&mut **db.conn().await, id, org).await?;

    sqlx::query(
        "UPDATE project_templates SET is_archived = TRUE, updated_at = NOW() \
         WHERE id = $1 AND organisation_id = $2",
    )
    .bind(id)
    .bind(org)
    .execute(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_delete(
        &mut **db.conn().await,
        &ctx,
        "project_template",
        Some(id),
        json!({"name": before.name}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

// ---------------------------------------------------------------------------
// Create a project from a template
// ---------------------------------------------------------------------------

pub async fn create_from_template(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    body: web::Json<FromTemplate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let org = org_of(&user)?;
    let template = fetch_visible(&mut **db.conn().await, body.template_id, org).await?;
    let payload = &template.payload;

    let client_name = match body.client_id {
        Some(cid) => Some(resolve_client(&mut **db.conn().await, cid, Some(org)).await?),
        None => body.client_name.clone(),
    };
    let start = body.start_date.unwrap_or_else(|| Utc::now().date_naive());
    let description = body
        .description
        .clone()
        .or_else(|| template.description.clone());

    // Work out the schedule first, so the project's end date can be set on insert.
    let planned = plan_tasks(payload, start);
    let end = planned.iter().map(|t| t.end).max();

    let sql = format!(
        "INSERT INTO projects (organisation_id, created_by, name, description, project_number, \
         client_name, client_id, country_code, start_date, end_date, budget, template_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) RETURNING {PROJECT_COLUMNS}"
    );
    let project = sqlx::query_as::<_, ProjectRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(user.id)
        .bind(body.name.trim())
        .bind(&description)
        .bind(&body.project_number)
        .bind(&client_name)
        .bind(body.client_id)
        .bind(&body.country_code)
        .bind(start)
        .bind(end)
        .bind(body.budget)
        .bind(template.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    sqlx::query(
        "INSERT INTO project_versions (project_id, version_number, name, description, snapshot, created_by) \
         VALUES ($1, 1, 'Initial Version', $2, $3, $4)",
    )
    .bind(project.id)
    .bind(format!("Created from template: {}", template.name))
    .bind(json!({
        "name": project.name,
        "description": project.description,
        "status": project.status,
        "template": template.name,
    }))
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;

    // Tasks, in order, so each can reference the ids of the tasks it follows.
    let mut task_ids: Vec<String> = Vec::with_capacity(planned.len());
    for task in &planned {
        let deps: Vec<String> = task
            .depends_on
            .iter()
            .map(|i| task_ids[*i].clone())
            .collect();
        let row: (Uuid,) = sqlx::query_as(
            "INSERT INTO schedule_tasks (project_id, organisation_id, name, start_date, end_date, \
             duration, progress, status, dependencies) \
             VALUES ($1, $2, $3, $4, $5, $6, 0, 'not_started', $7) RETURNING id",
        )
        .bind(project.id)
        .bind(org)
        .bind(&task.name)
        .bind(task.start)
        .bind(task.end)
        .bind(task.days)
        .bind(deps)
        .fetch_one(&mut **db.conn().await)
        .await?;
        task_ids.push(row.0.to_string());
    }

    let estimate_count = insert_estimates(&db, project.id, org, payload).await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "project",
        Some(project.id),
        json!({
            "name": project.name,
            "template": template.name,
            "tasks": task_ids.len(),
            "estimate_items": estimate_count,
        }),
    )
    .await?;

    let mut out = project_json(&project);
    if let Some(map) = out.as_object_mut() {
        map.insert("tasks_created".into(), json!(task_ids.len()));
        map.insert("estimate_items_created".into(), json!(estimate_count));
        map.insert("template_id".into(), json!(template.id.to_string()));
        map.insert("design_template".into(), json!(template.design_template));
    }
    Ok(HttpResponse::Created().json(out))
}

struct PlannedTask {
    name: String,
    start: NaiveDate,
    end: NaiveDate,
    days: i32,
    depends_on: Vec<usize>,
}

/// Lays the template's tasks out from `start`: a task begins on the day after the last task it
/// follows ends (or on its own `offset_days` from the start, if later), and lasts `days` days.
fn plan_tasks(payload: &Value, start: NaiveDate) -> Vec<PlannedTask> {
    let Some(tasks) = payload.get("tasks").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut planned: Vec<PlannedTask> = Vec::with_capacity(tasks.len());
    for (i, task) in tasks.iter().enumerate() {
        let days = task
            .get("days")
            .and_then(Value::as_i64)
            .unwrap_or(1)
            .clamp(1, 3650) as i32;
        let offset = task
            .get("offset_days")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, 36500);
        // Only earlier tasks count as dependencies, which also rules out cycles.
        let depends_on: Vec<usize> = task
            .get("depends_on")
            .and_then(Value::as_array)
            .map(|deps| {
                deps.iter()
                    .filter_map(Value::as_u64)
                    .map(|d| d as usize)
                    .filter(|d| *d < i)
                    .collect()
            })
            .unwrap_or_default();

        let mut begin = start + Duration::days(offset);
        for d in &depends_on {
            begin = begin.max(planned[*d].end + Duration::days(1));
        }
        planned.push(PlannedTask {
            name: task
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Task")
                .to_string(),
            start: begin,
            end: begin + Duration::days(i64::from(days) - 1),
            days,
            depends_on,
        });
    }
    planned
}

async fn insert_estimates(
    db: &Db,
    project_id: Uuid,
    org: Uuid,
    payload: &Value,
) -> ApiResult<usize> {
    let Some(items) = payload.get("estimate_items").and_then(Value::as_array) else {
        return Ok(0);
    };
    let mut subtotal = Decimal::ZERO;
    let mut count = 0;
    for item in items {
        let quantity = value_to_decimal(item.get("quantity")).unwrap_or(Decimal::ONE);
        let rate = value_to_decimal(item.get("rate")).unwrap_or(Decimal::ZERO);
        let amount = round_money(quantity * rate);
        subtotal += amount;
        insert_estimate(
            db,
            project_id,
            org,
            item.get("description")
                .and_then(Value::as_str)
                .unwrap_or("Item"),
            quantity,
            item.get("unit").and_then(Value::as_str).unwrap_or("ls"),
            rate,
            amount,
            item.get("category").and_then(Value::as_str),
        )
        .await?;
        count += 1;
    }

    let pct = payload
        .get("contingency_pct")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if pct > 0.0 && count > 0 {
        let pct_dec = value_to_decimal(Some(&json!(pct))).unwrap_or(Decimal::ZERO);
        let amount = round_money(subtotal * pct_dec / Decimal::from(100));
        insert_estimate(
            db,
            project_id,
            org,
            &format!("Contingency ({pct}%)"),
            Decimal::ONE,
            "ls",
            amount,
            amount,
            Some("Contingency"),
        )
        .await?;
        count += 1;
    }
    Ok(count)
}

#[allow(clippy::too_many_arguments)]
async fn insert_estimate(
    db: &Db,
    project_id: Uuid,
    org: Uuid,
    description: &str,
    quantity: Decimal,
    unit: &str,
    rate: Decimal,
    amount: Decimal,
    category: Option<&str>,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO estimate_items (project_id, organisation_id, description, quantity, unit, \
         rate, amount, category) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(project_id)
    .bind(org)
    .bind(description)
    .bind(quantity)
    .bind(unit)
    .bind(rate)
    .bind(amount)
    .bind(category)
    .execute(&mut **db.conn().await)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Save an existing project as a template
// ---------------------------------------------------------------------------

pub async fn save_as_template(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<SaveAsTemplate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let org = org_of(&user)?;
    let project_id = parse_uuid(&path, "Project")?;
    let project = fetch_project(&mut **db.conn().await, project_id, Some(org)).await?;
    let tasks = task_rows(&mut **db.conn().await, project_id).await?;
    let estimates = estimate_rows(&mut **db.conn().await, project_id).await?;

    let base = project
        .start_date
        .or_else(|| tasks.iter().map(|t| t.start_date).min());
    let position = |id: &str| tasks.iter().position(|t| t.id.to_string() == id);

    let task_values: Vec<Value> = tasks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let days = ((t.end_date - t.start_date).num_days() + 1).max(1);
            let offset = base.map_or(0, |b| (t.start_date - b).num_days().max(0));
            let depends_on: Vec<usize> = t
                .dependencies
                .clone()
                .unwrap_or_default()
                .iter()
                .filter_map(|d| position(d))
                .filter(|p| *p < i)
                .collect();
            json!({"name": t.name, "days": days, "offset_days": offset, "depends_on": depends_on})
        })
        .collect();

    let estimate_values: Vec<Value> = estimates
        .iter()
        .map(|e| {
            json!({
                "description": e.description,
                "unit": e.unit,
                "quantity": crate::util::decimal_to_f64(e.quantity),
                "rate": crate::util::decimal_to_f64(e.rate),
                "category": e.category,
            })
        })
        .collect();

    let duration = project
        .start_date
        .zip(project.end_date)
        .map(|(s, e)| (e - s).num_days() + 1);
    let payload = json!({
        "duration_days": duration,
        "contingency_pct": 0,
        "tasks": task_values,
        "estimate_items": estimate_values,
    });

    let sql = format!(
        "INSERT INTO project_templates (organisation_id, name, sector, category, description, \
         payload, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {TEMPLATE_COLUMNS}"
    );
    let row = sqlx::query_as::<_, TemplateRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(body.name.trim())
        .bind(body.sector.as_deref().unwrap_or("General"))
        .bind(&body.category)
        .bind(body.description.clone().or(project.description.clone()))
        .bind(payload)
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "project_template",
        Some(row.id),
        json!({"name": row.name, "from_project": project_id}),
    )
    .await?;
    Ok(HttpResponse::Created().json(template_json(&row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 1, d).unwrap()
    }

    #[test]
    fn tasks_follow_their_dependencies() {
        let payload = json!({"tasks": [
            {"name": "A", "days": 3},
            {"name": "B", "days": 2, "depends_on": [0]},
            {"name": "C", "days": 4, "depends_on": [0]},
            {"name": "D", "days": 1, "depends_on": [1, 2]},
        ]});
        let plan = plan_tasks(&payload, day(5));
        assert_eq!((plan[0].start, plan[0].end), (day(5), day(7)));
        assert_eq!(plan[1].start, day(8));
        assert_eq!(plan[2].end, day(11));
        // D waits for the later of B and C.
        assert_eq!(plan[3].start, day(12));
    }

    #[test]
    fn offset_days_delay_independent_tasks() {
        let payload = json!({"tasks": [{"name": "A", "days": 1, "offset_days": 10}]});
        assert_eq!(plan_tasks(&payload, day(1))[0].start, day(11));
    }

    #[test]
    fn forward_and_self_dependencies_are_ignored() {
        let payload = json!({"tasks": [
            {"name": "A", "days": 2, "depends_on": [0, 1]},
            {"name": "B", "days": 2, "depends_on": [0]},
        ]});
        let plan = plan_tasks(&payload, day(1));
        assert!(plan[0].depends_on.is_empty());
        assert_eq!(plan[1].start, day(3));
    }

    #[test]
    fn no_tasks_gives_empty_plan() {
        assert!(plan_tasks(&json!({}), day(1)).is_empty());
    }
}
