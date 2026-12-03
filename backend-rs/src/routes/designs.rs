use actix_web::{HttpRequest, HttpResponse, web};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::dto::{
    DesignAlternativeCreate, DesignAlternativeRow, DesignCreate, DesignRow, DesignUpdate,
    design_alternative_json, design_json,
};
use crate::engines::{compliance, generator};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::{assert_project, parse_uuid};
use crate::tx::Db;
use crate::util::round_to;
use serde_json::{Value, json};

const DESIGN_COLUMNS: &str = "id, project_id, name, type, status, parameters, score, \
cost_estimate, structural_rating, compliance_status, drawing_data, created_at, updated_at";

const ALT_COLUMNS: &str = "id, design_id, name, variant, parameters, score, cost_estimate, \
structural_rating, compliance_status, carbon_kg, is_selected, created_at";

/// The compliance result the server gives a design when it is saved: pass, warning or fail, or
/// `None` when it cannot be checked. The client never sets this. A generated design is generated
/// again from the inputs saved with it, and the chosen option's result is used. A design entered by
/// hand is checked from its parameters, when they hold the rule inputs.
fn auto_compliance(
    design_type: &str,
    parameters: &Value,
    drawing_data: Option<&Value>,
) -> Option<String> {
    let generated = drawing_data.filter(|d| d.get("generated") == Some(&json!(true)));
    if let Some(data) = generated {
        let template = data.get("template")?.as_str()?;
        let variant = data.get("variant")?.as_str()?;
        if template != design_type {
            return None;
        }
        let result = generator::generate(template, data.get("generation_inputs")?).ok()?;
        let chosen = result["alternatives"]
            .as_array()?
            .iter()
            .find(|alt| alt["variant"] == variant)?;
        return chosen["compliance"]["overall"].as_str().map(str::to_string);
    }
    compliance::validate_request(design_type, parameters).ok()?;
    compliance::check(design_type, parameters)["overall"]
        .as_str()
        .map(str::to_string)
}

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

    let compliance = auto_compliance(
        &body.design_type,
        &body.parameters,
        body.drawing_data.as_ref(),
    );
    let sql = format!(
        "INSERT INTO designs (project_id, name, type, parameters, status, cost_estimate, \
         structural_rating, drawing_data, compliance_status, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING {DESIGN_COLUMNS}"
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
        .bind(compliance)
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

    let mut row = qb
        .build_query_as::<DesignRow>()
        .fetch_one(&mut **db.conn().await)
        .await?;

    // The saved design is checked again, so its status always matches what was saved.
    let compliance = auto_compliance(&row.design_type, &row.parameters, row.drawing_data.as_ref());
    if compliance != row.compliance_status {
        let sql = format!(
            "UPDATE designs SET compliance_status = $1 WHERE id = $2 RETURNING {DESIGN_COLUMNS}"
        );
        row = sqlx::query_as::<_, DesignRow>(AssertSqlSafe(sql))
            .bind(compliance)
            .bind(design_id)
            .fetch_one(&mut **db.conn().await)
            .await?;
    }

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
         structural_rating, carbon_kg, compliance_status) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         RETURNING {ALT_COLUMNS}"
    );
    let row = sqlx::query_as::<_, DesignAlternativeRow>(AssertSqlSafe(sql))
        .bind(design_id)
        .bind(&body.name)
        .bind(&body.variant)
        .bind(&body.parameters)
        .bind(body.cost_estimate)
        .bind(body.structural_rating)
        .bind(body.carbon_kg)
        .bind(&body.compliance_status)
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

/// A chosen option or the lowest-carbon compliant one: name, cost and carbon.
type Pick = Option<(String, f64, f64)>;
/// A design's name with its chosen option and its lowest-carbon compliant option.
type Best = (String, Pick, Pick);

/// Decimal to f64 for the JSON response. Missing values stay null.
fn dec(value: Option<rust_decimal::Decimal>) -> Option<f64> {
    value.and_then(|v| v.to_string().parse::<f64>().ok())
}

/// `GET /api/projects/{id}/carbon-cost`: the project's estimate cost by category, every design with
/// its options, the selected options' totals, and a hint where a lower-carbon option is available.
/// Options that fail their compliance check are never suggested.
pub async fn carbon_cost(
    db: Db,
    user: AuthUser,
    path: web::Path<String>,
) -> ApiResult<HttpResponse> {
    let project_id = assert_project(&mut **db.conn().await, &path, &user).await?;

    let categories: Vec<(String, Option<rust_decimal::Decimal>)> = sqlx::query_as(
        "SELECT COALESCE(category, 'Uncategorised'), SUM(amount) FROM estimate_items \
         WHERE project_id = $1 GROUP BY 1 ORDER BY 1",
    )
    .bind(project_id)
    .fetch_all(&mut **db.conn().await)
    .await?;
    let estimate_total: f64 = categories.iter().filter_map(|(_, sum)| dec(*sum)).sum();

    type Row = (
        Uuid,
        String,
        String,
        Option<Uuid>,
        Option<String>,
        Option<String>,
        Option<rust_decimal::Decimal>,
        Option<rust_decimal::Decimal>,
        Option<String>,
        Option<bool>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT d.id, d.name, d.type, a.id, a.name, a.variant, a.cost_estimate, a.carbon_kg, \
         a.compliance_status, a.is_selected FROM designs d \
         LEFT JOIN design_alternatives a ON a.design_id = d.id \
         WHERE d.project_id = $1 ORDER BY d.created_at, a.created_at",
    )
    .bind(project_id)
    .fetch_all(&mut **db.conn().await)
    .await?;

    // Group the rows by design, keeping the order they came in.
    let mut designs: Vec<(Uuid, String, String, Vec<Value>)> = Vec::new();
    let mut hints: Vec<String> = Vec::new();
    let mut selected_cost = 0.0_f64;
    let mut selected_carbon = 0.0_f64;
    let mut seen: std::collections::HashMap<Uuid, usize> = std::collections::HashMap::new();
    // (design name, selected option, lowest-carbon compliant option) for hints
    let mut best: Vec<Best> = Vec::new();

    for (
        design_id,
        design_name,
        design_type,
        alt_id,
        alt_name,
        variant,
        cost,
        carbon,
        compliance,
        is_selected,
    ) in rows
    {
        let index = *seen.entry(design_id).or_insert_with(|| {
            designs.push((
                design_id,
                design_name.clone(),
                design_type.clone(),
                Vec::new(),
            ));
            designs.len() - 1
        });
        let Some(alt_id) = alt_id else { continue };
        let cost_f = dec(cost);
        let carbon_f = dec(carbon);
        if is_selected == Some(true) {
            selected_cost += cost_f.unwrap_or(0.0);
            selected_carbon += carbon_f.unwrap_or(0.0);
        }
        designs[index].3.push(json!({
            "id": alt_id.to_string(),
            "name": alt_name,
            "variant": variant,
            "cost_estimate": cost_f,
            "carbon_kg": carbon_f,
            "compliance_status": compliance,
            "is_selected": is_selected.unwrap_or(false),
        }));

        let entry = match best.iter().position(|(n, _, _)| n == &design_name) {
            Some(i) => i,
            None => {
                best.push((design_name.clone(), None, None));
                best.len() - 1
            }
        };
        let label = alt_name.clone().unwrap_or_default();
        if is_selected == Some(true)
            && let (Some(c), Some(k)) = (cost_f, carbon_f)
        {
            best[entry].1 = Some((label.clone(), c, k));
        }
        if compliance.as_deref() != Some("fail")
            && let (Some(c), Some(k)) = (cost_f, carbon_f)
            && best[entry].2.as_ref().is_none_or(|(_, _, bk)| k < *bk)
        {
            best[entry].2 = Some((label, c, k));
        }
    }

    for (design_name, selected, lowest) in &best {
        let (Some((sel_name, sel_cost, sel_carbon)), Some((low_name, low_cost, low_carbon))) =
            (selected, lowest)
        else {
            continue;
        };
        if low_name == sel_name || *sel_carbon <= 0.0 || low_carbon >= sel_carbon {
            continue;
        }
        let carbon_saving = (sel_carbon - low_carbon) / sel_carbon * 100.0;
        if *sel_cost > 0.0 {
            let cost_change = (low_cost - sel_cost) / sel_cost * 100.0;
            if cost_change <= 0.0 {
                hints.push(format!(
                    "{design_name}: {low_name} saves {carbon_saving:.0}% carbon and costs {:.0}% less than {sel_name}",
                    -cost_change
                ));
            } else {
                hints.push(format!(
                    "{design_name}: {low_name} saves {carbon_saving:.0}% carbon for {cost_change:.0}% more cost than {sel_name}"
                ));
            }
        }
    }

    let designs_json: Vec<Value> = designs
        .into_iter()
        .map(|(id, name, design_type, alternatives)| {
            json!({"id": id.to_string(), "name": name, "type": design_type, "alternatives": alternatives})
        })
        .collect();
    Ok(HttpResponse::Ok().json(json!({
        "project_id": project_id.to_string(),
        "estimate": {
            "total": round_to(estimate_total, 2),
            "by_category": categories.iter().map(|(c, sum)| json!({"category": c, "amount": dec(*sum)})).collect::<Vec<_>>(),
        },
        "selected": {
            "cost_estimate": round_to(selected_cost, 2),
            "carbon_kg": round_to(selected_carbon, 1),
        },
        "designs": designs_json,
        "hints": hints,
    })))
}

/// `POST /api/projects/{id}/designs/{design_id}/alternatives/{alt_id}/select`: marks one option as the
/// chosen one for its design, and clears the others. The project totals use the chosen options.
pub async fn select_alternative(
    req: HttpRequest,
    db: Db,
    user: AuthUser,
    path: web::Path<(String, String, String)>,
) -> ApiResult<HttpResponse> {
    user.require_write()?;
    let (project_path, design_path, alt_path) = path.into_inner();
    let project_id = assert_project(&mut **db.conn().await, &project_path, &user).await?;
    let design_id = parse_uuid(&design_path, "Design")?;
    let alt_id = parse_uuid(&alt_path, "Alternative")?;

    let owns: Option<(Uuid,)> = sqlx::query_as(
        "SELECT a.id FROM design_alternatives a JOIN designs d ON d.id = a.design_id \
         WHERE a.id = $1 AND a.design_id = $2 AND d.project_id = $3",
    )
    .bind(alt_id)
    .bind(design_id)
    .bind(project_id)
    .fetch_optional(&mut **db.conn().await)
    .await?;
    if owns.is_none() {
        return Err(ApiError::not_found("Alternative not found"));
    }

    sqlx::query("UPDATE design_alternatives SET is_selected = (id = $2) WHERE design_id = $1")
        .bind(design_id)
        .bind(alt_id)
        .execute(&mut **db.conn().await)
        .await?;

    let ctx = crate::audit::AuditContext::from_request(&req, Some(&user));
    crate::audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "design_alternative",
        Some(alt_id),
        Value::Null,
        json!({"is_selected": true, "design_id": design_id.to_string()}),
    )
    .await?;
    Ok(HttpResponse::Ok().json(json!({"id": alt_id.to_string(), "is_selected": true})))
}
