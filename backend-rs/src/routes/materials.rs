use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::dto::{MaterialCreate, MaterialRow, MaterialUpdate, PaginationQuery, material_json};
use crate::error::{ApiError, ApiResult};
use crate::tx::Db;
use crate::util::round_to;

const MATERIAL_COLUMNS: &str = "id, name, category, unit, unit_cost, supplier, supplier_id, grade, \
carbon_footprint, availability";

pub async fn list_materials(
    db: Db,
    user: AuthUser,
    query: web::Query<PaginationQuery>,
) -> ApiResult<HttpResponse> {
    let (skip, limit) = query.resolve(50, Some(200))?;
    let org = user.organisation_id;

    let pattern = query.like_pattern();

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM materials WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE \
         AND ($2::text IS NULL OR name ILIKE $2 OR category ILIKE $2 OR supplier ILIKE $2)",
    )
    .bind(org)
    .bind(&pattern)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let sql = format!(
        "SELECT {MATERIAL_COLUMNS} FROM materials WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND COALESCE(is_archived, FALSE) = FALSE \
         AND ($4::text IS NULL OR name ILIKE $4 OR category ILIKE $4 OR supplier ILIKE $4) \
         ORDER BY lower(name) OFFSET $2 LIMIT $3"
    );
    let rows = sqlx::query_as::<_, MaterialRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(skip)
        .bind(limit)
        .bind(&pattern)
        .fetch_all(&mut **db.conn().await)
        .await?;

    Ok(HttpResponse::Ok()
        .insert_header(("X-Total-Count", total.0.to_string()))
        .json(rows.iter().map(material_json).collect::<Vec<_>>()))
}

pub async fn create_material(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    body: web::Json<MaterialCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;
    let availability = body
        .availability
        .clone()
        .unwrap_or_else(|| "in_stock".to_string());

    let supplier = match body.supplier_id {
        Some(sid) => Some(
            crate::routes::parties::resolve_supplier(&mut **db.conn().await, sid, Some(org))
                .await?,
        ),
        None => body.supplier.clone(),
    };

    let sql = format!(
        "INSERT INTO materials (organisation_id, name, category, unit, unit_cost, supplier, \
         supplier_id, grade, carbon_footprint, availability) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING {MATERIAL_COLUMNS}"
    );
    let row = sqlx::query_as::<_, MaterialRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(&body.name)
        .bind(&body.category)
        .bind(&body.unit)
        .bind(body.unit_cost)
        .bind(&supplier)
        .bind(body.supplier_id)
        .bind(&body.grade)
        .bind(body.carbon_footprint)
        .bind(&availability)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = material_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "material",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn get_material(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = crate::routes::common::parse_uuid(&path, "Material")?;
    let sql = format!(
        "SELECT {MATERIAL_COLUMNS} FROM materials WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2 AND COALESCE(is_archived, FALSE) = FALSE"
    );
    let row = sqlx::query_as::<_, MaterialRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(user.organisation_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Material not found"))?;

    Ok(HttpResponse::Ok().json(material_json(&row)))
}

pub async fn update_material(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<MaterialUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let id = crate::routes::common::parse_uuid(&path, "Material")?;

    let sql = format!(
        "SELECT {MATERIAL_COLUMNS} FROM materials WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2 AND COALESCE(is_archived, FALSE) = FALSE"
    );
    let exists = sqlx::query_as::<_, MaterialRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(user.organisation_id)
        .fetch_optional(&mut **db.conn().await)
        .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Material not found"));
    }

    let linked_supplier = match body.supplier_id {
        Some(sid) => Some(
            crate::routes::parties::resolve_supplier(
                &mut **db.conn().await,
                sid,
                user.organisation_id,
            )
            .await?,
        ),
        None => None,
    };

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE materials SET ");
    {
        let mut sep = qb.separated(", ");
        if let Some(ref v) = body.name {
            sep.push("name = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.category {
            sep.push("category = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.unit {
            sep.push("unit = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.unit_cost {
            sep.push("unit_cost = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = linked_supplier {
            sep.push("supplier = ");
            sep.push_bind_unseparated(v);
            sep.push("supplier_id = ");
            sep.push_bind_unseparated(body.supplier_id);
        } else if let Some(ref v) = body.supplier {
            // A free-text name replaces any linked supplier.
            sep.push("supplier = ");
            sep.push_bind_unseparated(v);
            sep.push("supplier_id = NULL");
        }
        if let Some(ref v) = body.grade {
            sep.push("grade = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.carbon_footprint {
            sep.push("carbon_footprint = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.availability {
            sep.push("availability = ");
            sep.push_bind_unseparated(v);
        }
    }
    qb.push(" WHERE id = ");
    qb.push_bind(id);
    qb.push(" RETURNING ");
    qb.push(MATERIAL_COLUMNS);

    let row = qb
        .build_query_as::<MaterialRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = material_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Update,
        "material",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}

pub async fn delete_material(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = crate::routes::common::parse_uuid(&path, "Material")?;
    let result = sqlx::query(
        "UPDATE materials SET is_archived = TRUE WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2 AND COALESCE(is_archived, FALSE) = FALSE",
    )
    .bind(id)
    .bind(user.organisation_id)
    .execute(&mut **db.conn().await)
    .await?;

    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Material not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "material",
        &serde_json::json!({"id": id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn live_prices(_user: AuthUser) -> ApiResult<HttpResponse> {
    let base: &[(&str, &str, f64, &str)] = &[
        ("conc_20mpa", "Concrete 20 MPa", 320.0, "m³"),
        ("conc_25mpa", "Concrete 25 MPa", 345.0, "m³"),
        ("conc_30mpa", "Concrete 30 MPa", 375.0, "m³"),
        ("steel_rebar_16mm", "Reinforcing Steel 16mm", 3.20, "kg"),
        ("timber_pine_rg15", "Pine Radiata RG15", 1850.0, "m³"),
        ("aggregate_gap20", "Gap 20 Basecourse", 42.0, "tonne"),
    ];

    let mut prices = serde_json::Map::new();
    for (mat_id, name, base_cost, unit) in base {
        let pct = round_to(-0.08 + fastrand::f64() * 0.20, 4);
        prices.insert(
            (*mat_id).to_string(),
            json!({
                "name": name,
                "unit": unit,
                "unit_cost": round_to(base_cost * (1.0 + pct), 2),
                "change_pct": round_to(pct * 100.0, 1),
                "direction": if pct >= 0.0 { "up" } else { "down" },
            }),
        );
    }

    let timestamp = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.6fZ")
        .to_string();

    Ok(HttpResponse::Ok().json(json!({
        "prices": Value::Object(prices),
        "timestamp": timestamp,
        "source": "NZ supplier price feed (simulated)",
    })))
}

#[allow(dead_code)]
fn _unused_uuid() -> Uuid {
    Uuid::nil()
}
