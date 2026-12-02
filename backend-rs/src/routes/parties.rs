//! Clients and suppliers: organisation master data. The two share one implementation.
//! Records are archived (`is_archived = TRUE`), never hard-deleted, because projects, materials
//! and purchase orders reference them.

use actix_web::{HttpRequest, HttpResponse, web};
use serde::Deserialize;
use serde_json::json;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::AuthUser;
use crate::dto::{PartyCreate, PartyRow, PartyUpdate, like_pattern, party_json};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::parse_uuid;
use crate::tx::Db;

const CLIENT_COLUMNS: &str = "id, name, contact_name, email, phone, address, notes, \
NULL::varchar AS category, NULL::varchar AS payment_terms, \
COALESCE(is_archived, FALSE) AS is_archived, created_at, updated_at";

const SUPPLIER_COLUMNS: &str = "id, name, contact_name, email, phone, address, notes, category, \
payment_terms, COALESCE(is_archived, FALSE) AS is_archived, created_at, updated_at";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Client,
    Supplier,
}

impl Kind {
    fn table(self) -> &'static str {
        match self {
            Kind::Client => "clients",
            Kind::Supplier => "suppliers",
        }
    }

    fn columns(self) -> &'static str {
        match self {
            Kind::Client => CLIENT_COLUMNS,
            Kind::Supplier => SUPPLIER_COLUMNS,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::Client => "Client",
            Kind::Supplier => "Supplier",
        }
    }

    fn entity(self) -> &'static str {
        match self {
            Kind::Client => "client",
            Kind::Supplier => "supplier",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct PartyQuery {
    #[serde(default)]
    skip: Option<i64>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    q: Option<String>,
    /// `true` lists archived records instead of active ones.
    #[serde(default)]
    archived: Option<bool>,
}

fn org_of(user: &AuthUser) -> ApiResult<Uuid> {
    user.organisation_id
        .ok_or_else(|| ApiError::bad_request("User is not attached to an organisation"))
}

/// A name that already exists in the organisation comes back from Postgres as a unique violation.
fn map_write_error(kind: Kind, err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(ref db_err) = err
        && db_err.code().as_deref() == Some("23505")
    {
        return ApiError::conflict(format!("A {} with that name already exists", kind.entity()));
    }
    ApiError::from(err)
}

async fn fetch_one(
    conn: &mut sqlx::PgConnection,
    kind: Kind,
    id: Uuid,
    org: Uuid,
) -> ApiResult<PartyRow> {
    let sql = format!(
        "SELECT {} FROM {} WHERE id = $1 AND organisation_id = $2",
        kind.columns(),
        kind.table()
    );
    sqlx::query_as::<_, PartyRow>(AssertSqlSafe(sql))
        .bind(id)
        .bind(org)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("{} not found", kind.label())))
}

async fn list(db: Db, user: AuthUser, query: PartyQuery, kind: Kind) -> ApiResult<HttpResponse> {
    let org = org_of(&user)?;
    let skip = query.skip.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(50).clamp(0, 200);
    if !(0..=200).contains(&limit) {
        return Err(ApiError::validation(
            "limit",
            "ensure this value is between 0 and 200",
        ));
    }
    let archived = query.archived.unwrap_or(false);
    let pattern = like_pattern(query.q.as_deref());

    let count_sql = format!(
        "SELECT COUNT(*) FROM {} WHERE organisation_id = $1 \
         AND COALESCE(is_archived, FALSE) = $2 \
         AND ($3::text IS NULL OR name ILIKE $3 OR contact_name ILIKE $3)",
        kind.table()
    );
    let total: (i64,) = sqlx::query_as(AssertSqlSafe(count_sql))
        .bind(org)
        .bind(archived)
        .bind(&pattern)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let sql = format!(
        "SELECT {} FROM {} WHERE organisation_id = $1 AND COALESCE(is_archived, FALSE) = $2 \
         AND ($3::text IS NULL OR name ILIKE $3 OR contact_name ILIKE $3) \
         ORDER BY lower(name) OFFSET $4 LIMIT $5",
        kind.columns(),
        kind.table()
    );
    let rows = sqlx::query_as::<_, PartyRow>(AssertSqlSafe(sql))
        .bind(org)
        .bind(archived)
        .bind(&pattern)
        .bind(skip)
        .bind(limit)
        .fetch_all(&mut **db.conn().await)
        .await?;

    Ok(HttpResponse::Ok()
        .insert_header(("X-Total-Count", total.0.to_string()))
        .json(rows.iter().map(party_json).collect::<Vec<_>>()))
}

/// Inserts one client or supplier row in the request transaction.
async fn insert_party(
    db: &Db,
    org: Uuid,
    name: &str,
    body: &PartyCreate,
    kind: Kind,
) -> ApiResult<PartyRow> {
    match kind {
        Kind::Client => {
            let sql = format!(
                "INSERT INTO clients (organisation_id, name, contact_name, email, phone, address, notes) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {CLIENT_COLUMNS}"
            );
            sqlx::query_as::<_, PartyRow>(AssertSqlSafe(sql))
                .bind(org)
                .bind(name)
                .bind(&body.contact_name)
                .bind(&body.email)
                .bind(&body.phone)
                .bind(&body.address)
                .bind(&body.notes)
                .fetch_one(&mut **db.conn().await)
                .await
        }
        Kind::Supplier => {
            let sql = format!(
                "INSERT INTO suppliers (organisation_id, name, contact_name, email, phone, address, \
                 notes, category, payment_terms) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
                 RETURNING {SUPPLIER_COLUMNS}"
            );
            sqlx::query_as::<_, PartyRow>(AssertSqlSafe(sql))
                .bind(org)
                .bind(name)
                .bind(&body.contact_name)
                .bind(&body.email)
                .bind(&body.phone)
                .bind(&body.address)
                .bind(&body.notes)
                .bind(&body.category)
                .bind(&body.payment_terms)
                .fetch_one(&mut **db.conn().await)
                .await
        }
    }
    .map_err(|e| map_write_error(kind, e))
}

async fn create(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    body: PartyCreate,
    kind: Kind,
) -> ApiResult<HttpResponse> {
    body.validate()?;
    let org = org_of(&user)?;
    let name = body.name.trim().to_string();

    let row = insert_party(&db, org, &name, &body, kind).await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        kind.entity(),
        Some(row.id),
        body.audit_json(),
    )
    .await?;

    Ok(HttpResponse::Created().json(party_json(&row)))
}

async fn get_one(db: Db, user: AuthUser, id: &str, kind: Kind) -> ApiResult<HttpResponse> {
    let id = parse_uuid(id, kind.label())?;
    let org = org_of(&user)?;
    let row = fetch_one(&mut **db.conn().await, kind, id, org).await?;
    Ok(HttpResponse::Ok().json(party_json(&row)))
}

async fn update(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    id: &str,
    body: PartyUpdate,
    kind: Kind,
) -> ApiResult<HttpResponse> {
    body.validate()?;
    if crate::dto::no_fields_set(&body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }
    let id = parse_uuid(id, kind.label())?;
    let org = org_of(&user)?;
    let before = fetch_one(&mut **db.conn().await, kind, id, org).await?;

    let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new("UPDATE ");
    qb.push(kind.table());
    qb.push(" SET updated_at = NOW()");
    if let Some(ref v) = body.name {
        qb.push(", name = ").push_bind(v.trim().to_string());
    }
    if let Some(ref v) = body.contact_name {
        qb.push(", contact_name = ").push_bind(v);
    }
    if let Some(ref v) = body.email {
        qb.push(", email = ").push_bind(v);
    }
    if let Some(ref v) = body.phone {
        qb.push(", phone = ").push_bind(v);
    }
    if let Some(ref v) = body.address {
        qb.push(", address = ").push_bind(v);
    }
    if let Some(ref v) = body.notes {
        qb.push(", notes = ").push_bind(v);
    }
    if matches!(kind, Kind::Supplier) {
        if let Some(ref v) = body.category {
            qb.push(", category = ").push_bind(v);
        }
        if let Some(ref v) = body.payment_terms {
            qb.push(", payment_terms = ").push_bind(v);
        }
    }
    if let Some(v) = body.is_archived {
        qb.push(", is_archived = ").push_bind(v);
    }
    qb.push(" WHERE id = ").push_bind(id);
    qb.push(" AND organisation_id = ").push_bind(org);
    qb.push(" RETURNING ").push(kind.columns());

    let row = qb
        .build_query_as::<PartyRow>()
        .fetch_one(&mut **db.conn().await)
        .await
        .map_err(|e| map_write_error(kind, e))?;

    // A renamed party keeps the old text column on linked records in step, so reports and
    // older screens that read the text still show the current name.
    if before.name != row.name {
        propagate_rename(&db, kind, row.id, &row.name).await?;
    }

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        kind.entity(),
        Some(row.id),
        party_json(&before),
        party_json(&row),
    )
    .await?;

    Ok(HttpResponse::Ok().json(party_json(&row)))
}

async fn propagate_rename(db: &Db, kind: Kind, id: Uuid, name: &str) -> ApiResult<()> {
    match kind {
        Kind::Client => {
            sqlx::query("UPDATE projects SET client_name = $1 WHERE client_id = $2")
                .bind(name)
                .bind(id)
                .execute(&mut **db.conn().await)
                .await?;
        }
        Kind::Supplier => {
            sqlx::query("UPDATE materials SET supplier = $1 WHERE supplier_id = $2")
                .bind(name)
                .bind(id)
                .execute(&mut **db.conn().await)
                .await?;
            sqlx::query("UPDATE purchase_orders SET supplier_name = $1 WHERE supplier_id = $2")
                .bind(name)
                .bind(id)
                .execute(&mut **db.conn().await)
                .await?;
        }
    }
    Ok(())
}

async fn archive(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    id: &str,
    kind: Kind,
) -> ApiResult<HttpResponse> {
    let id = parse_uuid(id, kind.label())?;
    let org = org_of(&user)?;
    let before = fetch_one(&mut **db.conn().await, kind, id, org).await?;

    let sql = format!(
        "UPDATE {} SET is_archived = TRUE, updated_at = NOW() WHERE id = $1 AND organisation_id = $2",
        kind.table()
    );
    sqlx::query(AssertSqlSafe(sql))
        .bind(id)
        .bind(org)
        .execute(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_delete(
        &mut **db.conn().await,
        &ctx,
        kind.entity(),
        Some(id),
        json!({"name": before.name}),
    )
    .await?;

    Ok(HttpResponse::NoContent().finish())
}

// ---- clients ---------------------------------------------------------------------------

pub async fn list_clients(
    db: Db,
    user: AuthUser,
    query: web::Query<PartyQuery>,
) -> ApiResult<HttpResponse> {
    list(db, user, query.into_inner(), Kind::Client).await
}

pub async fn create_client(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    body: web::Json<PartyCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    create(db, req, user, body.into_inner(), Kind::Client).await
}

pub async fn get_client(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    get_one(db, user, &path, Kind::Client).await
}

pub async fn update_client(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<PartyUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    update(db, req, user, &path, body.into_inner(), Kind::Client).await
}

pub async fn delete_client(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    archive(db, req, user, &path, Kind::Client).await
}

// ---- suppliers -------------------------------------------------------------------------

pub async fn list_suppliers(
    db: Db,
    user: AuthUser,
    query: web::Query<PartyQuery>,
) -> ApiResult<HttpResponse> {
    list(db, user, query.into_inner(), Kind::Supplier).await
}

pub async fn create_supplier(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    body: web::Json<PartyCreate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    create(db, req, user, body.into_inner(), Kind::Supplier).await
}

pub async fn get_supplier(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    get_one(db, user, &path, Kind::Supplier).await
}

pub async fn update_supplier(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
    body: web::Json<PartyUpdate>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    update(db, req, user, &path, body.into_inner(), Kind::Supplier).await
}

pub async fn delete_supplier(
    db: Db,
    req: HttpRequest,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    archive(db, req, user, &path, Kind::Supplier).await
}

// ---- links used by other resources -----------------------------------------------------

/// Resolves a client id from a request body to its name, requiring it to belong to the caller's
/// organisation. Foreign or unknown ids are a 404, as for every other org-scoped lookup.
pub async fn resolve_client(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    org: Option<Uuid>,
) -> ApiResult<String> {
    resolve_name(conn, "clients", "Client", id, org).await
}

pub async fn resolve_supplier(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    org: Option<Uuid>,
) -> ApiResult<String> {
    resolve_name(conn, "suppliers", "Supplier", id, org).await
}

async fn resolve_name(
    conn: &mut sqlx::PgConnection,
    table: &'static str,
    label: &str,
    id: Uuid,
    org: Option<Uuid>,
) -> ApiResult<String> {
    let sql = format!(
        "SELECT name FROM {table} WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2 \
         AND COALESCE(is_archived, FALSE) = FALSE"
    );
    let row: Option<(String,)> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(id)
        .bind(org)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(|r| r.0)
        .ok_or_else(|| ApiError::not_found(format!("{label} not found")))
}

/// A team member in the caller's organisation, for task assignment. Returns their full name.
pub async fn resolve_assignee(
    conn: &mut sqlx::PgConnection,
    id: Uuid,
    org: Option<Uuid>,
) -> ApiResult<String> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT first_name, last_name FROM users WHERE id = $1 \
         AND organisation_id IS NOT DISTINCT FROM $2 AND COALESCE(is_active, TRUE) = TRUE",
    )
    .bind(id)
    .bind(org)
    .fetch_optional(&mut *conn)
    .await?;
    row.map(|(first, last)| format!("{first} {last}"))
        .ok_or_else(|| ApiError::not_found("User not found"))
}

/// Largest number of rows accepted in one import.
const IMPORT_MAX_ROWS: usize = 500;

/// Imports clients or suppliers from CSV: `name` is required, and `contact_name, email, phone,
/// address, notes` are optional. Suppliers may also set `category` and `payment_terms`. Every row is
/// checked first. If any row fails, the file is refused with each error listed and nothing is written.
async fn import(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Payload,
    kind: Kind,
) -> ApiResult<HttpResponse> {
    use crate::upload::{MAX_UPLOAD_BYTES, read_file_field};

    user.require_write()?;
    let org = org_of(&user)?;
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
    if !headers.iter().any(|h| h == "name") {
        return Err(ApiError::unprocessable("CSV must have a name column"));
    }

    let mut rows: Vec<PartyCreate> = Vec::new();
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
        let field = |name: &str| -> Option<String> {
            headers
                .iter()
                .position(|h| h == name)
                .and_then(|i| record.get(i))
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let row = PartyCreate {
            name: field("name").unwrap_or_default(),
            contact_name: field("contact_name"),
            email: field("email"),
            phone: field("phone"),
            address: field("address"),
            notes: field("notes"),
            category: if kind == Kind::Supplier {
                field("category")
            } else {
                None
            },
            payment_terms: if kind == Kind::Supplier {
                field("payment_terms")
            } else {
                None
            },
        };
        match row.validate() {
            Ok(()) => rows.push(row),
            Err(e) => errors.push(format!("Row {row_no}: {e}")),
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

    for row in &rows {
        insert_party(&db, org, row.name.trim(), row, kind).await?;
    }

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        &format!("{}_import", kind.entity()),
        None,
        json!({"imported": rows.len(), "file": file.filename}),
    )
    .await?;
    Ok(HttpResponse::Created().json(json!({"imported": rows.len()})))
}

pub async fn import_clients(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Payload,
) -> ApiResult<HttpResponse> {
    import(req, db, user, payload, Kind::Client).await
}

pub async fn import_suppliers(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Payload,
) -> ApiResult<HttpResponse> {
    import(req, db, user, payload, Kind::Supplier).await
}
