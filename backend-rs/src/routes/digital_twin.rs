use actix_web::http::StatusCode;
use actix_web::{HttpRequest, HttpResponse, web};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::dto::{ReadingRow, ReadingsQuery, SensorRow, reading_json, sensor_json};
use crate::error::{ApiError, ApiResult};
use crate::tx::Db;
use crate::upload::{MAX_UPLOAD_BYTES, parse_timestamp, read_file_field};
use crate::util::{value_to_decimal, value_to_f64};

const SENSOR_COLUMNS: &str = "id, label, unit, project_id, warning_high, critical_high, \
    warning_low, critical_low, is_active, created_at";

fn text_field(data: &Value, key: &str) -> String {
    match data.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.trim().to_string(),
        Some(other) => other.to_string().trim().to_string(),
    }
}

/// Fetches a sensor scoped to the caller's organisation, or 404.
async fn owned_sensor(db: Db, sensor_id: Uuid, org: Option<Uuid>) -> ApiResult<SensorRow> {
    let sql = format!(
        "SELECT {SENSOR_COLUMNS} FROM sensor_definitions \
         WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2"
    );
    sqlx::query_as::<_, SensorRow>(AssertSqlSafe(sql))
        .bind(sensor_id)
        .bind(org)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::not_found("Sensor not found"))
}

fn sensor_id_or_404(raw: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(raw).map_err(|_| ApiError::not_found("Sensor not found"))
}

pub async fn list_sensors(db: Db, user: AuthUser) -> ApiResult<HttpResponse> {
    let rows = sqlx::query_as::<_, SensorRow>(AssertSqlSafe(format!(
        "SELECT {SENSOR_COLUMNS} FROM sensor_definitions \
         WHERE organisation_id IS NOT DISTINCT FROM $1 AND is_active = TRUE \
         ORDER BY created_at ASC"
    )))
    .bind(user.organisation_id)
    .fetch_all(&mut **db.conn().await)
    .await?;
    Ok(HttpResponse::Ok().json(rows.iter().map(sensor_json).collect::<Vec<_>>()))
}

pub async fn create_sensor(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let data = payload.into_inner();
    let label = text_field(&data, "label");
    let unit = text_field(&data, "unit");
    if label.is_empty() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "label is required",
        ));
    }

    let project_id = match data.get("project_id") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let raw = v
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| v.to_string());
            let project_uuid =
                Uuid::parse_str(&raw).map_err(|_| ApiError::not_found("Project not found"))?;
            crate::routes::common::fetch_project(
                &mut **db.conn().await,
                project_uuid,
                user.organisation_id,
            )
            .await
            .map_err(|_| ApiError::not_found("Project not found"))?;
            Some(project_uuid)
        }
    };

    let row = sqlx::query_as::<_, SensorRow>(AssertSqlSafe(format!(
        "INSERT INTO sensor_definitions \
         (organisation_id, project_id, label, unit, warning_high, critical_high, warning_low, critical_low) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {SENSOR_COLUMNS}"
    )))
    .bind(user.organisation_id)
    .bind(project_id)
    .bind(label)
    .bind(unit)
    .bind(value_to_decimal(data.get("warning_high")))
    .bind(value_to_decimal(data.get("critical_high")))
    .bind(value_to_decimal(data.get("warning_low")))
    .bind(value_to_decimal(data.get("critical_low")))
    .fetch_one(&mut **db.conn().await)
    .await?;

    let snapshot = sensor_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "sensor",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

pub async fn delete_sensor(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let sensor_id = sensor_id_or_404(&path)?;
    let result = sqlx::query(
        "DELETE FROM sensor_definitions WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2",
    )
    .bind(sensor_id)
    .bind(user.organisation_id)
    .execute(&mut **db.conn().await)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Sensor not found"));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Delete,
        "sensor",
        &serde_json::json!({"id": sensor_id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn list_readings(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    query: web::Query<ReadingsQuery>,
) -> ApiResult<HttpResponse> {
    let sensor_id = sensor_id_or_404(&path)?;
    owned_sensor(db.clone(), sensor_id, user.organisation_id).await?;

    let limit = query.limit.unwrap_or(60).clamp(1, 500);
    let mut rows = sqlx::query_as::<_, ReadingRow>(
        "SELECT id, value, recorded_at FROM sensor_readings \
         WHERE sensor_id = $1 ORDER BY recorded_at DESC LIMIT $2",
    )
    .bind(sensor_id)
    .bind(limit)
    .fetch_all(&mut **db.conn().await)
    .await?;
    // Python returns the window oldest-first.
    rows.reverse();

    let body: Vec<Value> = rows.iter().map(reading_json).collect();
    Ok(HttpResponse::Ok().json(body))
}

pub async fn add_reading(
    req: HttpRequest,
    state: web::Data<crate::state::AppState>,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let sensor_id = sensor_id_or_404(&path)?;
    let sensor = owned_sensor(db.clone(), sensor_id, user.organisation_id).await?;

    let data = payload.into_inner();
    let value = value_to_f64(data.get("value"))
        .ok_or_else(|| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "value is required"))?;

    let recorded_at = match data.get("recorded_at").and_then(Value::as_str) {
        Some(raw) if !raw.is_empty() => parse_timestamp(raw).ok_or_else(|| {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Invalid recorded_at format. Use ISO 8601.",
            )
        })?,
        _ => Utc::now(),
    };

    let row = sqlx::query_as::<_, ReadingRow>(
        "INSERT INTO sensor_readings (sensor_id, value, recorded_at) VALUES ($1, $2, $3) \
         RETURNING id, value, recorded_at",
    )
    .bind(sensor_id)
    .bind(finite_decimal(value)?)
    .bind(recorded_at)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let level = alert_level(value, &sensor);
    if let (true, Some(project_id)) = (level != "normal", sensor.project_id) {
        let payload = serde_json::json!({
            "type": "sensor_alert",
            "sensor_id": sensor_id.to_string(),
            "label": sensor.label,
            "level": level,
            "value": value,
            "recorded_at": crate::util::iso_or_now(Some(recorded_at)),
        });
        let ws_state = state.clone();
        let room = project_id.to_string();
        db.on_commit(move || ws_state.ws.broadcast(&room, &payload, None));
    }
    if level != "normal" {
        crate::webhooks::emit(
            &db,
            user.organisation_id,
            "sensor.threshold",
            serde_json::json!({
                "sensor_id": sensor_id.to_string(),
                "label": sensor.label,
                "level": level,
                "value": value,
                "project_id": sensor.project_id.map(|p| p.to_string()),
                "recorded_at": crate::util::iso_or_now(Some(recorded_at)),
            }),
        )
        .await?;
    }

    let mut snapshot = reading_json(&row);
    if let Some(map) = snapshot.as_object_mut() {
        map.insert("alert_level".into(), serde_json::json!(level));
    }
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "sensor_reading",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Created().json(snapshot))
}

/// `POST /api/digital-twin/import` — multipart CSV with columns `sensor_id,value[,recorded_at]`.
/// Rows referencing sensors outside the caller's organisation are reported, not imported.
pub async fn import_csv(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Payload,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let content_type = req
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let file = read_file_field(payload, &content_type, "file", MAX_UPLOAD_BYTES)
        .await?
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Only CSV files are accepted",
            )
        })?;

    if !file.filename.to_lowercase().ends_with(".csv") {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Only CSV files are accepted",
        ));
    }
    let text = std::str::from_utf8(
        file.bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(&file.bytes),
    )
    .map_err(|_| {
        ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "File must be UTF-8 encoded",
        )
    })?;

    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers = reader
        .headers()
        .map_err(|e| {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("Invalid CSV: {e}"),
            )
        })?
        .clone();
    let has = |name: &str| headers.iter().any(|h| h.trim() == name);
    if !(has("sensor_id") && has("value")) {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!(
                "CSV must have columns: sensor_id, value (and optionally recorded_at). Found: {:?}",
                headers.iter().collect::<Vec<_>>()
            ),
        ));
    }

    let org_sensor_ids: std::collections::HashSet<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM sensor_definitions WHERE organisation_id IS NOT DISTINCT FROM $1",
    )
    .bind(user.organisation_id)
    .fetch_all(&mut **db.conn().await)
    .await?
    .into_iter()
    .collect();

    let mut imported = 0_u64;
    let mut errors: Vec<String> = Vec::new();
    let mut pending: Vec<(Uuid, f64, DateTime<Utc>)> = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row_no = index + 2; // header is line 1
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
                .position(|h| h.trim() == name)
                .and_then(|i| record.get(i))
                .unwrap_or("")
                .trim()
                .to_string()
        };

        let raw_sensor = field("sensor_id");
        let raw_value = field("value");
        let raw_ts = field("recorded_at");

        let sensor = match Uuid::parse_str(&raw_sensor) {
            Ok(id) if org_sensor_ids.contains(&id) => id,
            _ => {
                errors.push(format!(
                    "Row {row_no}: sensor_id '{raw_sensor}' not found or not in your organisation"
                ));
                continue;
            }
        };
        let value = match raw_value.parse::<f64>() {
            Ok(v) if v.is_finite() => v,
            _ => {
                errors.push(format!("Row {row_no}: invalid value '{raw_value}'"));
                continue;
            }
        };
        let recorded_at = if raw_ts.is_empty() {
            Utc::now()
        } else {
            match parse_timestamp(&raw_ts) {
                Some(ts) => ts,
                None => {
                    errors.push(format!("Row {row_no}: invalid recorded_at '{raw_ts}'"));
                    continue;
                }
            }
        };
        pending.push((sensor, value, recorded_at));
        imported += 1;
    }

    if !pending.is_empty() {
        // One transaction so a database failure cannot leave a half-imported file behind.
        for (sensor, value, recorded_at) in &pending {
            sqlx::query(
                "INSERT INTO sensor_readings (sensor_id, value, recorded_at) VALUES ($1, $2, $3)",
            )
            .bind(sensor)
            .bind(finite_decimal(*value)?)
            .bind(recorded_at)
            .execute(&mut **db.conn().await)
            .await?;
        }
    }

    // One summary row for the batch: the readings were written in this transaction, so a failed
    // audit write rolls the whole import back.
    let summary = serde_json::json!({"imported": imported, "errors": errors.len()});
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Create,
        "sensor_reading_import",
        &summary,
    )
    .await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "imported": imported,
        "errors": errors,
    })))
}

/// A reading as a decimal. NaN and infinity have no decimal form, so they are refused rather than
/// stored as zero.
fn finite_decimal(value: f64) -> ApiResult<Decimal> {
    Decimal::from_f64_retain(value)
        .ok_or_else(|| ApiError::validation("value", "must be a finite number"))
}

/// Where a reading falls against a sensor's thresholds. Critical beats warning. A missing
/// threshold does not trigger.
fn alert_level(value: f64, sensor: &SensorRow) -> &'static str {
    let above =
        |limit: Option<Decimal>| limit.is_some_and(|l| value >= crate::util::decimal_to_f64(l));
    let below =
        |limit: Option<Decimal>| limit.is_some_and(|l| value <= crate::util::decimal_to_f64(l));
    if above(sensor.critical_high) || below(sensor.critical_low) {
        "critical"
    } else if above(sensor.warning_high) || below(sensor.warning_low) {
        "warning"
    } else {
        "normal"
    }
}

/// `PUT /api/digital-twin/sensors/{sensor_id}`. Sends only the fields to change. A threshold
/// cannot be cleared this way; delete and re-create the sensor to remove one.
pub async fn update_sensor(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let sensor_id = sensor_id_or_404(&path)?;
    owned_sensor(db.clone(), sensor_id, user.organisation_id).await?;

    let data = payload.into_inner();
    let label = data
        .get("label")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string());
    let unit = data
        .get("unit")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string());
    if label.as_deref() == Some("") {
        return Err(ApiError::validation("label", "must not be empty"));
    }
    let thresholds = [
        value_to_decimal(data.get("warning_high")),
        value_to_decimal(data.get("critical_high")),
        value_to_decimal(data.get("warning_low")),
        value_to_decimal(data.get("critical_low")),
    ];
    let is_active = data.get("is_active").and_then(Value::as_bool);
    if label.is_none()
        && unit.is_none()
        && is_active.is_none()
        && thresholds.iter().all(Option::is_none)
    {
        return Err(ApiError::validation("body", "no fields to update"));
    }

    let row = sqlx::query_as::<_, SensorRow>(AssertSqlSafe(format!(
        "UPDATE sensor_definitions SET \
           label = COALESCE($3, label), unit = COALESCE($4, unit), \
           warning_high = COALESCE($5, warning_high), critical_high = COALESCE($6, critical_high), \
           warning_low = COALESCE($7, warning_low), critical_low = COALESCE($8, critical_low), \
           is_active = COALESCE($9, is_active) \
         WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2 RETURNING {SENSOR_COLUMNS}"
    )))
    .bind(sensor_id)
    .bind(user.organisation_id)
    .bind(label)
    .bind(unit)
    .bind(thresholds[0])
    .bind(thresholds[1])
    .bind(thresholds[2])
    .bind(thresholds[3])
    .bind(is_active)
    .fetch_one(&mut **db.conn().await)
    .await?;

    let snapshot = sensor_json(&row);
    crate::audit::record_change(
        &db,
        &req,
        &user,
        crate::audit::Verb::Update,
        "sensor",
        &snapshot,
    )
    .await?;
    Ok(HttpResponse::Ok().json(snapshot))
}
