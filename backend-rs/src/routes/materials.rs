use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;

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

    // No supplier feed is connected, so these are the catalogue's reference rates with no movement.
    // They are not invented changes: change_pct and direction are null.
    let mut prices = serde_json::Map::new();
    for (mat_id, name, base_cost, unit) in base {
        prices.insert(
            (*mat_id).to_string(),
            json!({
                "name": name,
                "unit": unit,
                "unit_cost": round_to(*base_cost, 2),
                "change_pct": null,
                "direction": null,
            }),
        );
    }

    let timestamp = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.6fZ")
        .to_string();

    Ok(HttpResponse::Ok().json(json!({
        "prices": Value::Object(prices),
        "timestamp": timestamp,
        "source": "reference rates (no supplier feed connected)",
    })))
}

/// Largest number of rows accepted in one materials import.
const IMPORT_MAX_ROWS: usize = 500;

/// `POST /api/materials/import`: a CSV with columns `name, category, unit, unit_cost` and optionally
/// `grade, supplier, carbon_footprint, availability`. Every row is checked first. If any row fails,
/// the file is refused with every error listed and nothing is written.
pub async fn import_materials(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Payload,
) -> ApiResult<HttpResponse> {
    use crate::upload::{MAX_UPLOAD_BYTES, read_file_field};
    use rust_decimal::Decimal;

    user.require_write()?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;
    let content_type = req
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let file = read_file_field(payload, &content_type, "file", MAX_UPLOAD_BYTES)
        .await?
        .ok_or_else(|| ApiError::unprocessable("A CSV file is required"))?;
    if !file.filename.to_lowercase().ends_with(".csv") {
        return Err(ApiError::unprocessable("Only CSV files are accepted"));
    }
    let text = std::str::from_utf8(
        file.bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(&file.bytes),
    )
    .map_err(|_| ApiError::unprocessable("File must be UTF-8 encoded"))?;

    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .map_err(|e| ApiError::unprocessable(format!("Invalid CSV: {e}")))?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    for required in ["name", "category", "unit", "unit_cost"] {
        if !headers.iter().any(|h| h == required) {
            return Err(ApiError::unprocessable(format!(
                "CSV must have columns: name, category, unit, unit_cost. Missing: {required}"
            )));
        }
    }

    struct ParsedRow {
        name: String,
        category: String,
        unit: String,
        unit_cost: Decimal,
        grade: Option<String>,
        supplier: Option<String>,
        carbon: Option<Decimal>,
        availability: String,
    }

    let mut rows: Vec<ParsedRow> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row_no = index + 2; // the header is line 1
        if rows.len() + errors.len() >= IMPORT_MAX_ROWS {
            return Err(ApiError::unprocessable(format!(
                "A file may contain at most {IMPORT_MAX_ROWS} rows"
            )));
        }
        let record = match record {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("Row {row_no}: {e}"));
                continue;
            }
        };
        let field = |name: &str| -> String {
            headers
                .iter()
                .position(|h| h == name)
                .and_then(|i| record.get(i))
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let optional = |name: &str| {
            let v = field(name);
            (!v.is_empty()).then_some(v)
        };

        let name = field("name");
        let category = field("category");
        let unit = field("unit");
        let mut row_errors: Vec<String> = Vec::new();
        if name.is_empty() || name.chars().count() > 200 {
            row_errors.push("name is required (200 characters at most)".to_string());
        }
        if category.is_empty() || category.chars().count() > 100 {
            row_errors.push("category is required (100 characters at most)".to_string());
        }
        if unit.is_empty() || unit.chars().count() > 20 {
            row_errors.push("unit is required (20 characters at most)".to_string());
        }
        let unit_cost = match field("unit_cost").parse::<Decimal>() {
            Ok(v) if v >= Decimal::ZERO => Some(v),
            _ => {
                row_errors.push(format!(
                    "unit_cost '{}' must be a number of 0 or more",
                    field("unit_cost")
                ));
                None
            }
        };
        let carbon = match optional("carbon_footprint") {
            None => None,
            Some(raw) => match raw.parse::<Decimal>() {
                Ok(v) if v >= Decimal::ZERO => Some(v),
                _ => {
                    row_errors.push(format!(
                        "carbon_footprint '{raw}' must be a number of 0 or more"
                    ));
                    None
                }
            },
        };

        if row_errors.is_empty() {
            rows.push(ParsedRow {
                name,
                category,
                unit,
                unit_cost: unit_cost.unwrap_or(Decimal::ZERO),
                grade: optional("grade"),
                supplier: optional("supplier"),
                carbon,
                availability: optional("availability").unwrap_or_else(|| "in_stock".to_string()),
            });
        } else {
            errors.push(format!("Row {row_no}: {}", row_errors.join("; ")));
        }
    }

    if !errors.is_empty() {
        let shown: Vec<String> = errors.iter().take(20).cloned().collect();
        let more = errors.len().saturating_sub(shown.len());
        let mut message = format!(
            "Nothing was imported. {} row(s) have errors: {}",
            errors.len(),
            shown.join(" | ")
        );
        if more > 0 {
            message.push_str(&format!(" (and {more} more)"));
        }
        return Err(ApiError::unprocessable(message));
    }
    if rows.is_empty() {
        return Err(ApiError::unprocessable("The file has no data rows"));
    }

    let sql = "INSERT INTO materials (organisation_id, name, category, unit, unit_cost, supplier, \
               grade, carbon_footprint, availability) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)";
    for row in &rows {
        sqlx::query(AssertSqlSafe(sql))
            .bind(org)
            .bind(&row.name)
            .bind(&row.category)
            .bind(&row.unit)
            .bind(row.unit_cost)
            .bind(&row.supplier)
            .bind(&row.grade)
            .bind(row.carbon)
            .bind(&row.availability)
            .execute(&mut **db.conn().await)
            .await?;
    }

    let ctx = crate::audit::AuditContext::from_request(&req, Some(&user));
    crate::audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "material_import",
        None,
        json!({"imported": rows.len(), "file": file.filename}),
    )
    .await?;
    Ok(HttpResponse::Created().json(json!({"imported": rows.len()})))
}
