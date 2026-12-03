use actix_web::{HttpRequest, HttpResponse, web};
use chrono::Utc;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::dto::{
    BomRow, PaginationQuery, PurchaseOrderCreate, PurchaseOrderRow, PurchaseOrderUpdate, bom_json,
    purchase_order_json,
};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{fetch_project, parse_uuid};
use crate::tx::Db;
use crate::util::decimal_to_f64;

const PO_COLUMNS: &str = "id, po_number, project_id, supplier_name, supplier_id, status, total_value, \
line_items, created_at";

const BOM_COLUMNS: &str = "id, title, project_id, line_items, total_value, created_at";

// ---------------------------------------------------------------------------
// Purchase orders
// ---------------------------------------------------------------------------

pub async fn list_purchase_orders(
    db: Db,
    user: AuthUser,
    query: web::Query<PaginationQuery>,
) -> ApiResult<HttpResponse> {
    let skip = query.skip.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(50).clamp(0, 200);
    let pattern = query.like_pattern();
    let sql = format!(
        "SELECT {PO_COLUMNS} FROM purchase_orders WHERE organisation_id IS NOT DISTINCT FROM $1 \
         AND ($4::text IS NULL OR po_number ILIKE $4 OR supplier_name ILIKE $4) \
         ORDER BY created_at DESC OFFSET $2 LIMIT $3"
    );
    let rows = sqlx::query_as::<_, PurchaseOrderRow>(AssertSqlSafe(sql))
        .bind(user.organisation_id)
        .bind(skip)
        .bind(limit)
        .bind(&pattern)
        .fetch_all(&mut **db.conn().await)
        .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(purchase_order_json).collect::<Vec<_>>()))
}

/// Whether another purchase order in the organisation already has this number. The column is not
/// unique, so the handlers check here. `except` is the order being edited, which may keep its number.
async fn po_number_in_use(
    conn: &mut sqlx::PgConnection,
    organisation_id: Option<Uuid>,
    number: &str,
    except: Option<Uuid>,
) -> ApiResult<bool> {
    let taken: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM purchase_orders WHERE organisation_id IS NOT DISTINCT FROM $1          AND po_number = $2 AND id IS DISTINCT FROM $3",
    )
    .bind(organisation_id)
    .bind(number)
    .bind(except)
    .fetch_optional(conn)
    .await?;
    Ok(taken.is_some())
}

pub async fn create_purchase_order(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    body: web::Json<PurchaseOrderCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;
    fetch_project(
        &mut **db.conn().await,
        body.project_id,
        user.organisation_id,
    )
    .await?;

    let supplier_name = match body.supplier_id {
        Some(sid) => {
            crate::routes::parties::resolve_supplier(&mut **db.conn().await, sid, Some(org)).await?
        }
        None => body.supplier_name.trim().to_string(),
    };

    if po_number_in_use(
        &mut **db.conn().await,
        user.organisation_id,
        &body.po_number,
        None,
    )
    .await?
    {
        return Err(ApiError::conflict(
            "A purchase order with this number already exists",
        ));
    }

    let sql = format!(
        "INSERT INTO purchase_orders (project_id, organisation_id, po_number, supplier_name, \
         supplier_id, status, total_value, line_items, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING {PO_COLUMNS}"
    );
    let row = sqlx::query_as::<_, PurchaseOrderRow>(AssertSqlSafe(sql))
        .bind(body.project_id)
        .bind(org)
        .bind(&body.po_number)
        .bind(&supplier_name)
        .bind(body.supplier_id)
        .bind(body.status.clone().unwrap_or_else(|| "draft".to_string()))
        .bind(body.total_value.unwrap_or(Decimal::ZERO))
        .bind(body.line_items.clone().unwrap_or_else(|| json!([])))
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = purchase_order_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "purchase_order",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn get_purchase_order(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let id = parse_uuid(&path, "Purchase order")?;
    let sql = format!(
        "SELECT {PO_COLUMNS} FROM purchase_orders WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2"
    );
    let row = sqlx::query_as::<_, PurchaseOrderRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(user.organisation_id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Purchase order not found"))?;
    Ok(HttpResponse::Ok().json(purchase_order_json(&row)))
}

pub async fn update_purchase_order(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<PurchaseOrderUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let id = parse_uuid(&path, "Purchase order")?;

    let exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM purchase_orders WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2",
    )
    .bind(id)
    .bind(user.organisation_id)
    .fetch_optional(&mut **db.conn().await)
    .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Purchase order not found"));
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

    if let Some(ref number) = body.po_number
        && po_number_in_use(
            &mut **db.conn().await,
            user.organisation_id,
            number,
            Some(id),
        )
        .await?
    {
        return Err(ApiError::conflict(
            "A purchase order with this number already exists",
        ));
    }

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE purchase_orders SET ");
    {
        let mut sep = qb.separated(", ");
        if let Some(ref v) = body.po_number {
            sep.push("po_number = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = linked_supplier {
            sep.push("supplier_name = ");
            sep.push_bind_unseparated(v);
            sep.push("supplier_id = ");
            sep.push_bind_unseparated(body.supplier_id);
        } else if let Some(ref v) = body.supplier_name {
            // A free-text name replaces any linked supplier.
            sep.push("supplier_name = ");
            sep.push_bind_unseparated(v);
            sep.push("supplier_id = NULL");
        }
        if let Some(ref v) = body.status {
            sep.push("status = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(v) = body.total_value {
            sep.push("total_value = ");
            sep.push_bind_unseparated(v);
        }
        if let Some(ref v) = body.line_items {
            sep.push("line_items = ");
            sep.push_bind_unseparated(v);
        }
    }
    qb.push(" WHERE id = ");
    qb.push_bind(id);
    qb.push(" RETURNING ");
    qb.push(PO_COLUMNS);

    let row = qb
        .build_query_as::<PurchaseOrderRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;
    let snapshot = purchase_order_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Update,
        "purchase_order",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}

pub async fn delete_purchase_order(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let id = parse_uuid(&path, "Purchase order")?;
    let result = sqlx::query(
        "DELETE FROM purchase_orders WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2",
    )
    .bind(id)
    .bind(user.organisation_id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Purchase order not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "purchase_order",
        &serde_json::json!({"id": id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

// ---------------------------------------------------------------------------
// Bills of materials
// ---------------------------------------------------------------------------

pub async fn list_boms(
    db: Db,
    user: AuthUser,
    query: web::Query<PaginationQuery>,
) -> ApiResult<HttpResponse> {
    let skip = query.skip.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(50).clamp(0, 200);
    let sql = format!(
        "SELECT {BOM_COLUMNS} FROM bills_of_materials WHERE organisation_id IS NOT DISTINCT FROM $1 \
         ORDER BY created_at DESC OFFSET $2 LIMIT $3"
    );
    let rows = sqlx::query_as::<_, BomRow>(AssertSqlSafe(sql))
        .bind(user.organisation_id)
        .bind(skip)
        .bind(limit)
        .fetch_all(&mut **db.conn().await)
        .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(bom_json).collect::<Vec<_>>()))
}

pub async fn create_bom(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    body: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let project_id = body.get("project_id").and_then(Value::as_str);
    let title = body.get("title").and_then(Value::as_str);
    let (Some(project_id), Some(title)) = (project_id, title) else {
        return Err(ApiError::unprocessable("project_id and title are required"));
    };

    let project_uuid = parse_uuid(project_id, "Project")?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let project = fetch_project(&mut **db.conn().await, project_uuid, user.organisation_id).await?;
    if project.is_archived {
        return Err(ApiError::not_found("Project not found"));
    }

    let items = sqlx::query_as::<_, crate::dto::EstimateRow>(
        "SELECT id, description, quantity, unit, rate, amount, category FROM estimate_items \
         WHERE project_id = $1",
    )
    .bind(project_uuid)
    .fetch_all(&mut **db.conn().await)
    .await?;

    let line_items: Vec<Value> = items
        .iter()
        .map(|item| {
            json!({
                "description": item.description,
                "quantity": decimal_to_f64(item.quantity),
                "unit": item.unit,
                "unit_price": decimal_to_f64(item.rate),
                "total": decimal_to_f64(item.amount),
                "category": item.category.clone().unwrap_or_default(),
            })
        })
        .collect();
    let total: Decimal = items.iter().map(|item| item.amount).sum();

    let sql = format!(
        "INSERT INTO bills_of_materials (project_id, organisation_id, title, line_items, total_value) \
         VALUES ($1, $2, $3, $4, $5) RETURNING {BOM_COLUMNS}"
    );
    let row = sqlx::query_as::<_, BomRow>(AssertSqlSafe(sql))
        .bind(project_uuid)
        .bind(org)
        .bind(title)
        .bind(Value::Array(line_items))
        .bind(total)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = bom_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "bom",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn create_po_from_bom(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let bom_id = parse_uuid(&path, "BOM")?;
    let org = user
        .organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))?;

    let bom = sqlx::query_as::<_, BomRow>(AssertSqlSafe(format!(
        "SELECT {BOM_COLUMNS} FROM bills_of_materials WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2"
    )))
    .bind(bom_id)
    .bind(user.organisation_id)
    .fetch_optional(&mut **db.conn().await)
    .await?
    .ok_or_else(|| ApiError::not_found("BOM not found"))?;

    let supplier_id = body
        .get("supplier_id")
        .and_then(Value::as_str)
        .map(|v| parse_uuid(v, "Supplier"))
        .transpose()?;
    let supplier_name = match supplier_id {
        Some(sid) => {
            crate::routes::parties::resolve_supplier(&mut **db.conn().await, sid, Some(org)).await?
        }
        None => body
            .get("supplier_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string(),
    };
    if supplier_name.is_empty() {
        return Err(ApiError::unprocessable("supplier_name is required"));
    }

    let requested = body
        .get("po_number")
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty());
    if let Some(ref number) = requested
        && po_number_in_use(&mut **db.conn().await, user.organisation_id, number, None).await?
    {
        return Err(ApiError::conflict(
            "A purchase order with this number already exists",
        ));
    }
    let po_number = requested.unwrap_or_else(|| {
        // Two POs in the same second must not share a number, so add a random suffix.
        let suffix = &Uuid::new_v4().simple().to_string()[..6];
        format!("PO-{}-{suffix}", Utc::now().format("%Y%m%d%H%M%S"))
    });

    // The order's total comes from its lines, so it always matches what is being bought.
    let lines = bom.line_items.clone().unwrap_or_else(|| json!([]));
    let total = po_total(&lines);

    let sql = format!(
        "INSERT INTO purchase_orders (project_id, organisation_id, po_number, supplier_name, \
         supplier_id, status, total_value, line_items, created_by) \
         VALUES ($1, $2, $3, $4, $5, 'draft', $6, $7, $8) RETURNING {PO_COLUMNS}"
    );
    let row = sqlx::query_as::<_, PurchaseOrderRow>(AssertSqlSafe(sql))
        .bind(bom.project_id)
        .bind(org)
        .bind(&po_number)
        .bind(&supplier_name)
        .bind(supplier_id)
        .bind(total)
        .bind(lines)
        .bind(user.id)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let snapshot = purchase_order_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "purchase_order",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

/// Sums the lines of a bill of materials to two decimal places. A line gives its `total`, or
/// else its quantity times its unit price. A line with neither counts as zero.
fn po_total(lines: &Value) -> Decimal {
    lines
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| {
            let num = |key: &str| line.get(key).and_then(Value::as_f64);
            let amount = num("total")
                .or_else(|| Some(num("quantity")? * num("unit_price")?))
                .unwrap_or(0.0);
            Decimal::from_f64_retain(amount)
                .unwrap_or(Decimal::ZERO)
                .round_dp(2)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_total_is_the_sum_of_the_lines() {
        let lines = json!([
            {"total": 6000.0},
            {"quantity": 3, "unit_price": 12.5},
            {"description": "no amount"},
        ]);
        assert_eq!(po_total(&lines), Decimal::new(603750, 2));
    }

    #[test]
    fn no_lines_means_no_total() {
        assert_eq!(po_total(&json!([])), Decimal::ZERO);
        assert_eq!(po_total(&Value::Null), Decimal::ZERO);
    }
}
