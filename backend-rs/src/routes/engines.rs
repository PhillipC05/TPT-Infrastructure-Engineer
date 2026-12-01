use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};

use crate::auth::AuthUser;
use crate::engines::anomaly::AnomalyEngine;
use crate::engines::{assistant, compliance, generator, materials};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{fetch_project, parse_uuid};
use crate::state::AppState;
use crate::tx::Db;
use crate::util::round_to;

pub async fn ai_status(state: web::Data<AppState>, _user: AuthUser) -> ApiResult<HttpResponse> {
    Ok(HttpResponse::Ok().json(state.ai.status_json()))
}

pub async fn compliance_check(
    _user: AuthUser,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    let design_type = payload
        .get("design_type")
        .and_then(Value::as_str)
        .unwrap_or("");
    let params = payload.get("params").cloned().unwrap_or_else(|| json!({}));
    compliance::validate_request(design_type, &params)
        .map_err(|msg| ApiError::validation("params", msg))?;
    Ok(HttpResponse::Ok().json(compliance::check(design_type, &params)))
}

/// The design templates that can be generated, with the parameter form for each.
pub async fn generation_templates(_user: AuthUser) -> ApiResult<HttpResponse> {
    Ok(HttpResponse::Ok().json(generator::templates()))
}

/// Body: `{ "template": "retaining_wall", "parameters": { ... } }`. Returns three alternatives
/// with geometry (2D section and plan, 3D model), quantities, cost, carbon and compliance.
pub async fn generate_design(
    state: web::Data<AppState>,
    req: HttpRequest,
    _user: AuthUser,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    crate::routes::auth::enforce_rate_limit(&state, &req, 30)?;
    let template = payload
        .get("template")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::validation("template", "field required"))?;
    let params = payload
        .get("parameters")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let result = generator::generate(template, &params)
        .map_err(|msg| ApiError::validation("parameters", msg))?;
    Ok(HttpResponse::Ok().json(result))
}

pub async fn design_types(_user: AuthUser) -> ApiResult<HttpResponse> {
    Ok(HttpResponse::Ok().json(json!({
        "design_types": [
            {"id": "retaining_wall",   "label": "Retaining Wall",  "standard": "AS 4678-2002"},
            {"id": "strip_foundation", "label": "Strip Foundation", "standard": "AS 2870-2011"},
            {"id": "box_culvert",      "label": "Box Culvert",      "standard": "AS/NZS 1597.2"},
            {"id": "stormwater_pipe",  "label": "Stormwater Pipe",  "standard": "AS/NZS 3500.3"},
            {"id": "road_cross_section", "label": "Road Cross-Section", "standard": "Design practice (indicative)"},
            {"id": "detention_pond",   "label": "Detention Pond",   "standard": "Design practice (indicative)"},
            {"id": "bridge_span",      "label": "Bridge Span",      "standard": "AS 5100 (indicative)"},
            {"id": "culvert_pipe",     "label": "Culvert Pipe",     "standard": "Design practice (indicative)"},
            {"id": "pump_station",     "label": "Pump Station",     "standard": "Design practice (indicative)"},
            {"id": "swale",            "label": "Swale and Rain Garden", "standard": "Rational method (indicative)"},
            {"id": "carpark",          "label": "Carpark",          "standard": "AS/NZS 2890.1 (indicative)"},
        ]
    })))
}

/// Body: `{ "rates": { "<item_id>": <unit_rate>, ... } }`.
/// Analyses first, then feeds the rates into the rolling baseline (same order as Python).
pub async fn anomaly_analyse(
    state: web::Data<AppState>,
    user: AuthUser,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    let pairs = rate_pairs(payload.get("rates"));
    // Organisations with no organisation share one baseline (the nil id), as they share the data.
    let org = user.organisation_id.unwrap_or_default();
    let mut engines = state
        .anomaly
        .lock()
        .map_err(|_| ApiError::internal("anomaly engine lock poisoned"))?;
    let engine = engines
        .entry(org)
        .or_insert_with(|| AnomalyEngine::new(2.0));
    let result = engine.analyse(&pairs);
    engine.record_rates(&pairs);
    Ok(HttpResponse::Ok().json(result))
}

fn rate_pairs(rates: Option<&Value>) -> Vec<(String, f64)> {
    rates
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                .collect()
        })
        .unwrap_or_default()
}

/// Body: `{ "question": "...", "project_id": "..." (optional) }`.
pub async fn assistant_ask(
    state: web::Data<AppState>,
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    crate::routes::auth::enforce_rate_limit(&state, &req, 20)?;
    let question = payload
        .get("question")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if question.is_empty() {
        return Err(ApiError::bad_request("question is required"));
    }
    // The project context is echoed back and may steer the answer, so it must be one the caller
    // can see. Anything else is a 404, as for every other project route.
    let project_id = match payload
        .get("project_id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
    {
        Some(raw) => {
            let uuid = parse_uuid(raw, "Project")?;
            let project = fetch_project(&mut **db.conn().await, uuid, user.organisation_id).await?;
            Some(project.id.to_string())
        }
        None => None,
    };
    let answer = assistant::answer(&state.ai, question, project_id.as_deref()).await;
    Ok(HttpResponse::Ok().json(answer))
}

/// Body: `{ "materials": { "<material_id>": qty, ... }, "plant_hours_total": n,
/// "project_area_m2": n, "project_type": "..." }`.
pub async fn carbon_calculate(
    _user: AuthUser,
    payload: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    let project_area_m2 = payload
        .get("project_area_m2")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);

    let mut scope3 = 0.0_f64;
    let mut breakdown = serde_json::Map::new();
    if let Some(items) = payload.get("materials").and_then(Value::as_object) {
        for (mat_id, qty_value) in items {
            let qty = qty_value.as_f64().unwrap_or(0.0);
            let carbon = materials::carbon_footprint(mat_id, qty);
            let category = materials::get(mat_id)
                .and_then(|m| {
                    m.get("category")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_else(|| "other".to_string());
            scope3 += carbon;
            breakdown.insert(
                mat_id.clone(),
                json!({
                    "carbon_tCO2": round_to(carbon, 3),
                    "category": category,
                    "qty": qty_value,
                }),
            );
        }
    }

    // Approximate Scope 1 from plant fuel (0.08 tCO2/hr × estimated hrs).
    let plant_hrs = payload
        .get("plant_hours_total")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let scope1 = plant_hrs * 0.08;
    // Scope 2 is purchased electricity × a grid factor. The default is an indicative NZ average
    // (0.10 kg CO2e per kWh); a caller with a supplier's factor can send its own.
    let electricity_kwh = payload
        .get("electricity_kwh")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .max(0.0);
    let grid_factor = payload
        .get("grid_factor_kg_per_kwh")
        .and_then(Value::as_f64)
        .filter(|f| f.is_finite() && *f >= 0.0)
        .unwrap_or(0.10);
    let scope2 = electricity_kwh * grid_factor / 1000.0;
    let total = scope1 + scope2 + scope3;
    let intensity = if project_area_m2 != 0.0 {
        round_to(total / project_area_m2, 4)
    } else {
        0.0
    };

    let project_type = payload
        .get("project_type")
        .and_then(Value::as_str)
        .unwrap_or("retaining_wall");
    let benchmark = match project_type {
        "retaining_wall" => 0.12,
        "road_construction" => 0.08,
        "building_structure" => 0.25,
        "bridge" => 0.35,
        _ => 0.15,
    };
    let vs_benchmark_pct = if benchmark != 0.0 {
        round_to((intensity - benchmark) / benchmark * 100.0, 1)
    } else {
        0.0
    };
    let rating = if vs_benchmark_pct <= -10.0 {
        "good"
    } else if vs_benchmark_pct <= 10.0 {
        "average"
    } else {
        "high"
    };

    Ok(HttpResponse::Ok().json(json!({
        "scope1_tCO2": round_to(scope1, 3),
        "scope2_tCO2": round_to(scope2, 3),
        "scope3_tCO2": round_to(scope3, 3),
        "total_tCO2": round_to(total, 3),
        "intensity_tCO2_per_m2": intensity,
        "benchmark_tCO2_per_m2": benchmark,
        "vs_benchmark_pct": vs_benchmark_pct,
        "rating": rating,
        "breakdown": breakdown,
    })))
}
