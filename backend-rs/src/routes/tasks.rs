use actix_web::{HttpRequest, HttpResponse, web};
use rust_decimal::Decimal;
use sqlx::AssertSqlSafe;

use crate::auth::AuthUser;
use crate::dto::{
    EstimateItemCreate, EstimateItemUpdate, EstimateRow, TaskCreate, TaskRow, TaskUpdate,
    estimate_json, task_json,
};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::assert_project;
use crate::tx::Db;
use crate::util::round_money;

const TASK_COLUMNS: &str = "id, name, start_date, end_date, duration, progress, status, \
dependencies, assignee, assignee_id";

const ESTIMATE_COLUMNS: &str = "id, description, quantity, unit, rate, amount, category";

// ---------------------------------------------------------------------------
// Schedule tasks
// ---------------------------------------------------------------------------

pub async fn list_tasks(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;
    let sql = format!(
        "SELECT {TASK_COLUMNS} FROM schedule_tasks WHERE project_id = $1 ORDER BY start_date"
    );
    let rows = sqlx::query_as::<_, TaskRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .fetch_all(&mut **db.conn().await)
        .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(task_json).collect::<Vec<_>>()))
}

pub async fn create_task(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<TaskCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let assignee = match body.assignee_id {
        Some(uid) => Some(
            crate::routes::parties::resolve_assignee(&mut **db.conn().await, uid, Some(org))
                .await?,
        ),
        None => body.assignee.clone(),
    };

    let sql = format!(
        "INSERT INTO schedule_tasks (project_id, organisation_id, name, start_date, end_date, \
         duration, progress, status, dependencies, assignee, assignee_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING {TASK_COLUMNS}"
    );
    let row = sqlx::query_as::<_, TaskRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .bind(org)
        .bind(&body.name)
        .bind(body.start_date)
        .bind(body.end_date)
        .bind(body.duration)
        .bind(body.progress.unwrap_or(0))
        .bind(
            body.status
                .clone()
                .unwrap_or_else(|| "not_started".to_string()),
        )
        .bind(body.dependencies.clone().unwrap_or_default())
        .bind(&assignee)
        .bind(body.assignee_id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = task_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "task",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn get_task(
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    let (project_path, task_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let task_id = crate::routes::common::parse_uuid(&task_path, "Task")?;

    let sql =
        format!("SELECT {TASK_COLUMNS} FROM schedule_tasks WHERE id = $1 AND project_id = $2");
    let row = sqlx::query_as::<_, TaskRow>(AssertSqlSafe(sql))
        .bind(task_id)
        .bind(project_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Task not found"))?;
    Ok(HttpResponse::Ok().json(task_json(&row)))
}

pub async fn update_task(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
    body: web::Json<TaskUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let (project_path, task_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let task_id = crate::routes::common::parse_uuid(&task_path, "Task")?;

    let exists: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM schedule_tasks WHERE id = $1 AND project_id = $2")
            .bind(task_id)
            .bind(project_id)
            .fetch_optional(&mut **db.conn().await)
            .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Task not found"));
    }

    let assignee_name = match body.assignee_id {
        Some(uid) => Some(
            crate::routes::parties::resolve_assignee(
                &mut **db.conn().await,
                uid,
                user.organisation_id,
            )
            .await?,
        ),
        None => None,
    };

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE schedule_tasks SET ");
    {
        let mut sep = qb.separated(", ");
        if let Some(ref v) = body.name {
            sep.push("name = ");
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
        if let Some(v) = body.duration {
            sep.push("duration = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.progress {
            sep.push("progress = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.status {
            sep.push("status = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.dependencies {
            sep.push("dependencies = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = assignee_name {
            sep.push("assignee = ");
            sep.push_bind_unseparated(v);
            sep.push("assignee_id = ");
            sep.push_bind_unseparated(body.assignee_id);
        } else if let Some(ref v) = body.assignee {
            // A free-text name replaces any linked team member.
            sep.push("assignee = ");
            sep.push_bind_unseparated(v);
            sep.push("assignee_id = NULL");
        }
    }
    qb.push(" WHERE id = ");
    qb.push_bind(task_id);
    qb.push(" RETURNING ");
    qb.push(TASK_COLUMNS);

    let row = qb
        .build_query_as::<TaskRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;
    let snapshot = task_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Update,
        "task",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}

pub async fn delete_task(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, task_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let task_id = crate::routes::common::parse_uuid(&task_path, "Task")?;

    let result = sqlx::query("DELETE FROM schedule_tasks WHERE id = $1 AND project_id = $2")
        .bind(task_id)
        .bind(project_id)
        .execute(&mut **db.conn().await)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Task not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "task",
        &serde_json::json!({"id": task_id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

// ---------------------------------------------------------------------------
// Estimate items
// ---------------------------------------------------------------------------

pub async fn list_estimates(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;
    let sql = format!("SELECT {ESTIMATE_COLUMNS} FROM estimate_items WHERE project_id = $1");
    let rows = sqlx::query_as::<_, EstimateRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .fetch_all(&mut **db.conn().await)
        .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(estimate_json).collect::<Vec<_>>()))
}

pub async fn create_estimate(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<EstimateItemCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let amount = round_money(body.quantity * body.rate);

    let sql = format!(
        "INSERT INTO estimate_items (project_id, organisation_id, description, quantity, unit, rate, amount, category) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {ESTIMATE_COLUMNS}"
    );
    let row = sqlx::query_as::<_, EstimateRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .bind(org)
        .bind(&body.description)
        .bind(body.quantity)
        .bind(&body.unit)
        .bind(body.rate)
        .bind(amount)
        .bind(&body.category)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = estimate_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "estimate_item",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn get_estimate(
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    let (project_path, item_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let item_id = crate::routes::common::parse_uuid(&item_path, "Estimate item")?;

    let sql =
        format!("SELECT {ESTIMATE_COLUMNS} FROM estimate_items WHERE id = $1 AND project_id = $2");
    let row = sqlx::query_as::<_, EstimateRow>(AssertSqlSafe(sql))
        .bind(item_id)
        .bind(project_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Estimate item not found"))?;
    Ok(HttpResponse::Ok().json(estimate_json(&row)))
}

pub async fn update_estimate(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
    body: web::Json<EstimateItemUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let (project_path, item_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let item_id = crate::routes::common::parse_uuid(&item_path, "Estimate item")?;

    let sql =
        format!("SELECT {ESTIMATE_COLUMNS} FROM estimate_items WHERE id = $1 AND project_id = $2");
    let existing = sqlx::query_as::<_, EstimateRow>(AssertSqlSafe(sql))
        .bind(item_id)
        .bind(project_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Estimate item not found"))?;

    let description = body.description.clone().unwrap_or(existing.description);
    let quantity = body.quantity.unwrap_or(existing.quantity);
    let unit = body.unit.clone().unwrap_or(existing.unit);
    let rate = body.rate.unwrap_or(existing.rate);
    let category = body.category.clone().or(existing.category);
    let amount: Decimal = round_money(quantity * rate);

    let sql = format!(
        "UPDATE estimate_items SET description = $2, quantity = $3, unit = $4, rate = $5, \
         amount = $6, category = $7 WHERE id = $1 RETURNING {ESTIMATE_COLUMNS}"
    );
    let row = sqlx::query_as::<_, EstimateRow>(AssertSqlSafe(sql))
        .bind(item_id)
        .bind(&description)
        .bind(quantity)
        .bind(&unit)
        .bind(rate)
        .bind(amount)
        .bind(&category)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = estimate_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Update,
        "estimate_item",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}

pub async fn delete_estimate(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, item_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let item_id = crate::routes::common::parse_uuid(&item_path, "Estimate item")?;

    let result = sqlx::query("DELETE FROM estimate_items WHERE id = $1 AND project_id = $2")
        .bind(item_id)
        .bind(project_id)
        .execute(&mut **db.conn().await)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Estimate item not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "estimate_item",
        &serde_json::json!({"id": item_id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}
