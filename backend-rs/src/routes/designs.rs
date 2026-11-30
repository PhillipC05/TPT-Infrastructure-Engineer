use actix_web::{HttpRequest, HttpResponse, web};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::dto::{
    DesignAlternativeCreate, DesignAlternativeRow, DesignCreate, DesignRow, DesignUpdate,
    design_alternative_json, design_json,
};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{assert_project, parse_uuid};
use crate::tx::Db;

const DESIGN_COLUMNS: &str = "id, project_id, name, type, status, parameters, score, \
cost_estimate, structural_rating, compliance_status, drawing_data, created_at, updated_at";

const ALT_COLUMNS: &str = "id, design_id, name, variant, parameters, score, cost_estimate, \
structural_rating, compliance_status, is_selected, created_at";

pub async fn list_designs(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;
    let sql = format!(
        "SELECT {DESIGN_COLUMNS} FROM designs WHERE project_id = $1 ORDER BY created_at DESC"
    );
    let rows = sqlx::query_as::<_, DesignRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .fetch_all(&mut **db.conn().await)
        .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(design_json).collect::<Vec<_>>()))
}

pub async fn create_design(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<DesignCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;

    let sql = format!(
        "INSERT INTO designs (project_id, name, type, parameters, status, cost_estimate, \
         structural_rating, drawing_data, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING {DESIGN_COLUMNS}"
    );
    let row = sqlx::query_as::<_, DesignRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .bind(&body.name)
        .bind(&body.design_type)
        .bind(&body.parameters)
        .bind(body.status.clone().unwrap_or_else(|| "draft".to_string()))
        .bind(body.cost_estimate)
        .bind(body.structural_rating)
        .bind(&body.drawing_data)
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = design_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "design",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn get_design(
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    let (project_path, design_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;

    let sql = format!("SELECT {DESIGN_COLUMNS} FROM designs WHERE id = $1 AND project_id = $2");
    let row = sqlx::query_as::<_, DesignRow>(AssertSqlSafe(sql))
        .bind(design_id)
        .bind(project_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Design not found"))?;
    Ok(HttpResponse::Ok().json(design_json(&row)))
}

pub async fn update_design(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
    body: web::Json<DesignUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let (project_path, design_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;

    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM designs WHERE id = $1 AND project_id = $2")
            .bind(design_id)
            .bind(project_id)
            .fetch_optional(&mut **db.conn().await)
            .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Design not found"));
    }

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE designs SET ");
    {
        let mut sep = qb.separated(", ");
        if let Some(ref v) = body.name {
            sep.push("name = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.design_type {
            sep.push("type = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.parameters {
            sep.push("parameters = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.status {
            sep.push("status = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.cost_estimate {
            sep.push("cost_estimate = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.structural_rating {
            sep.push("structural_rating = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.drawing_data {
            sep.push("drawing_data = ");
            sep.push_bind_unseparated(v);
        }
    }
    qb.push(" WHERE id = ");
    qb.push_bind(design_id);
    qb.push(" RETURNING ");
    qb.push(DESIGN_COLUMNS);

    let row = qb
        .build_query_as::<DesignRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;
    let snapshot = design_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Update,
        "design",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}

pub async fn delete_design(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, design_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;

    let result = sqlx::query("DELETE FROM designs WHERE id = $1 AND project_id = $2")
        .bind(design_id)
        .bind(project_id)
        .execute(&mut **db.conn().await)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Design not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "design",
        &serde_json::json!({"id": design_id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn list_alternatives(
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
) -> ApiResult<HttpResponse> {
    let (project_path, design_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;

    let sql = format!(
        "SELECT {ALT_COLUMNS} FROM design_alternatives WHERE design_id = $1 \
         AND design_id IN (SELECT id FROM designs WHERE project_id = $2)"
    );
    let rows = sqlx::query_as::<_, DesignAlternativeRow>(AssertSqlSafe(sql))
        .bind(design_id)
        .bind(project_id)
        .fetch_all(&mut **db.conn().await)
        .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(design_alternative_json).collect::<Vec<_>>()))
}

pub async fn create_alternative(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String)>,
    body: web::Json<DesignAlternativeCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let (project_path, design_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;

    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM designs WHERE id = $1 AND project_id = $2")
            .bind(design_id)
            .bind(project_id)
            .fetch_optional(&mut **db.conn().await)
            .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Design not found"));
    }

    let sql = format!(
        "INSERT INTO design_alternatives (design_id, name, variant, parameters, cost_estimate, \
         structural_rating) VALUES ($1, $2, $3, $4, $5, $6) RETURNING {ALT_COLUMNS}"
    );
    let row = sqlx::query_as::<_, DesignAlternativeRow>(AssertSqlSafe(sql))
        .bind(design_id)
        .bind(&body.name)
        .bind(&body.variant)
        .bind(&body.parameters)
        .bind(body.cost_estimate)
        .bind(body.structural_rating)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = design_alternative_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "design_alternative",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn delete_alternative(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String, String)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, design_path, alt_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;
    let alt_id = parse_uuid(&alt_path, "Design alternative")?;

    let result = sqlx::query(
        "DELETE FROM design_alternatives WHERE id = $1 AND design_id = $2 \
         AND design_id IN (SELECT id FROM designs WHERE project_id = $3)",
    )
    .bind(alt_id)
    .bind(design_id)
    .bind(project_id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Design alternative not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "design_alternative",
        &serde_json::json!({"id": alt_id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}
