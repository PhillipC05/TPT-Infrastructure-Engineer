//! Demo data for a fresh installation: `tpt-backend seed-demo`.
//!
//! Port of the original Python seed script (removed at the Rust cutover; see git history). Creates one
//! organisation, an owner user (`demo@tpt.local` / `Demo1234!`), four projects with their
//! versions and activity, a materials catalogue, schedules, estimates, purchase orders, BOMs,
//! reports and notifications. Does nothing if the demo user already exists. Everything is written
//! in one transaction, so a failure leaves the database as it was.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::str::FromStr;
use uuid::Uuid;

use crate::auth::hash_password;
use crate::error::{ApiError, ApiResult};

pub const DEMO_EMAIL: &str = "demo@tpt.local";
pub const DEMO_PASSWORD: &str = "Demo1234!";

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid seed date")
}

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).expect("valid seed decimal")
}

struct ProjectSeed {
    name: &'static str,
    number: &'static str,
    status: &'static str,
    description: &'static str,
    client: &'static str,
    budget: &'static str,
    start: NaiveDate,
    end: NaiveDate,
    lat: f64,
    lng: f64,
}

struct TaskSeed {
    name: &'static str,
    start: NaiveDate,
    end: NaiveDate,
    progress: i32,
    status: &'static str,
    assignee: &'static str,
}

struct EstimateSeed {
    description: &'static str,
    quantity: &'static str,
    unit: &'static str,
    rate: &'static str,
    category: &'static str,
}

/// (description, quantity, unit, rate)
type PoLine = (&'static str, &'static str, &'static str, &'static str);
/// (material, description, quantity, unit, rate)
type BomLine = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// Counts of what was written, for the command-line summary.
#[derive(Debug)]
pub struct SeedSummary {
    pub projects: usize,
    pub materials: usize,
}

pub async fn seed_demo(pool: &PgPool) -> ApiResult<Option<SeedSummary>> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(DEMO_EMAIL)
        .fetch_one(pool)
        .await?;
    if exists {
        return Ok(None);
    }

    let password_hash = hash_password(DEMO_PASSWORD)?;
    let mut tx = pool.begin().await?;

    let org_id: Uuid = sqlx::query_scalar(
        "INSERT INTO organisations (name, business_number, address, country_code) \
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind("Demo Organisation")
    .bind("123-456-789")
    .bind("1 Harbour Drive, Auckland 1010")
    .bind("NZ")
    .fetch_one(&mut *tx)
    .await?;

    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (organisation_id, email, hashed_password, first_name, last_name, \
         role, is_active, email_verified) \
         VALUES ($1, $2, $3, 'Demo', 'User', 'owner'::user_role, TRUE, TRUE) RETURNING id",
    )
    .bind(org_id)
    .bind(DEMO_EMAIL)
    .bind(&password_hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| ApiError::internal(format!("demo user insert failed: {e}")))?;

    let projects = seed_projects(&mut tx, org_id, user_id).await?;
    let materials = seed_materials(&mut tx, org_id).await?;
    seed_tasks(&mut tx, org_id, &projects).await?;
    seed_estimates(&mut tx, org_id, &projects).await?;
    seed_purchase_orders(&mut tx, org_id, user_id, &projects).await?;
    seed_boms(&mut tx, org_id, &projects).await?;
    seed_reports(&mut tx, org_id, user_id, &projects).await?;
    seed_notifications(&mut tx, user_id, &projects).await?;

    tx.commit().await?;
    Ok(Some(SeedSummary {
        projects: projects.len(),
        materials,
    }))
}

fn project_seeds() -> Vec<ProjectSeed> {
    vec![
        ProjectSeed {
            name: "Auckland Harbour Bridge Widening",
            number: "TPT-2024-001",
            status: "in_progress",
            description: "Structural widening of the Auckland Harbour Bridge to add two additional lanes \
                and a dedicated active transport path.",
            client: "NZ Transport Agency",
            budget: "48500000",
            start: date(2024, 3, 1),
            end: date(2026, 6, 30),
            lat: -36.8275,
            lng: 174.7661,
        },
        ProjectSeed {
            name: "Wellington Wastewater Treatment Upgrade",
            number: "TPT-2024-002",
            status: "planning",
            description: "Full replacement of primary and secondary treatment infrastructure at the \
                Moa Point Wastewater Treatment Plant.",
            client: "Wellington Water Ltd",
            budget: "22000000",
            start: date(2024, 6, 1),
            end: date(2025, 12, 31),
            lat: -41.3443,
            lng: 174.8218,
        },
        ProjectSeed {
            name: "Christchurch CBD Road Rehabilitation",
            number: "TPT-2025-001",
            status: "completed",
            description: "Full-depth reclamation and resurfacing of 14 km of central city roads \
                damaged in the 2011 earthquake sequence.",
            client: "Christchurch City Council",
            budget: "9750000",
            start: date(2025, 1, 15),
            end: date(2025, 8, 30),
            lat: -43.5320,
            lng: 172.6362,
        },
        ProjectSeed {
            name: "Hamilton Ring Road — Stage 3",
            number: "TPT-2025-002",
            status: "draft",
            description: "Design and construction of 8.2 km of new arterial road connecting the \
                Ruakura Inland Port to the Waikato Expressway.",
            client: "Waka Kotahi NZ Transport Agency",
            budget: "31200000",
            start: date(2025, 9, 1),
            end: date(2027, 3, 31),
            lat: -37.7870,
            lng: 175.2793,
        },
    ]
}

/// Inserts the projects with their version 1 snapshot and two activity entries each.
/// Returns the project ids in the order of `project_seeds()`.
async fn seed_projects(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
    user_id: Uuid,
) -> ApiResult<Vec<Uuid>> {
    let mut ids = Vec::new();
    for p in project_seeds() {
        let budget = dec(p.budget);
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO projects (organisation_id, created_by, name, project_number, status, \
             description, client_name, budget, start_date, end_date, country_code, latitude, \
             longitude, is_archived) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'NZ', $11, $12, FALSE) RETURNING id",
        )
        .bind(org_id)
        .bind(user_id)
        .bind(p.name)
        .bind(p.number)
        .bind(p.status)
        .bind(p.description)
        .bind(p.client)
        .bind(budget)
        .bind(p.start)
        .bind(p.end)
        .bind(p.lat)
        .bind(p.lng)
        .fetch_one(&mut **tx)
        .await?;

        let snapshot = json!({"name": p.name, "status": p.status, "budget": budget.to_string()});
        sqlx::query(
            "INSERT INTO project_versions (project_id, version_number, name, description, snapshot, created_by) \
             VALUES ($1, 1, 'Initial Version', 'Project created', $2, $3)",
        )
        .bind(id)
        .bind(snapshot)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;

        for (activity_type, content) in [
            (
                "project_created",
                format!("Project '{}' was created", p.name),
            ),
            ("status_updated", format!("Status set to {}", p.status)),
        ] {
            sqlx::query(
                "INSERT INTO project_activities (project_id, user_id, activity_type, content) \
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(user_id)
            .bind(activity_type)
            .bind(content)
            .execute(&mut **tx)
            .await?;
        }
        ids.push(id);
    }
    Ok(ids)
}

/// (name, category, unit, unit_cost, supplier, grade, carbon_footprint)
const MATERIALS: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    (
        "Structural Steel — Grade 300",
        "Steel",
        "tonne",
        "2850",
        "Pacific Steel",
        "Grade 300",
        "2.1",
    ),
    (
        "Reinforcing Bar 16mm (HD16)",
        "Steel",
        "tonne",
        "1650",
        "Pacific Steel",
        "Grade 500E",
        "1.8",
    ),
    (
        "Ready-Mix Concrete 30 MPa",
        "Concrete",
        "m³",
        "195",
        "Firth Industries",
        "30 MPa",
        "0.31",
    ),
    (
        "Ready-Mix Concrete 40 MPa",
        "Concrete",
        "m³",
        "215",
        "Firth Industries",
        "40 MPa",
        "0.33",
    ),
    (
        "Precast Concrete Panels",
        "Concrete",
        "m²",
        "420",
        "StressCrete",
        "40 MPa",
        "0.38",
    ),
    (
        "Asphalt AC14 (Wearing Course)",
        "Asphalt",
        "tonne",
        "135",
        "Fulton Hogan",
        "AC14",
        "0.09",
    ),
    (
        "Asphalt AC20 (Basecourse)",
        "Asphalt",
        "tonne",
        "125",
        "Downer NZ",
        "AC20",
        "0.08",
    ),
    (
        "Crushed Aggregate (GAP 40)",
        "Aggregate",
        "m³",
        "48",
        "Winstone Aggregates",
        "GAP 40",
        "0.02",
    ),
    (
        "Geotextile Fabric (non-woven)",
        "Geosynthetics",
        "m²",
        "3.20",
        "Tensar",
        "NW6",
        "0.005",
    ),
    (
        "HDPE Pipe DN300",
        "Pipe",
        "m",
        "88",
        "Iplex Pipelines",
        "PN12.5",
        "0.12",
    ),
    (
        "HDPE Pipe DN600",
        "Pipe",
        "m",
        "245",
        "Iplex Pipelines",
        "PN10",
        "0.25",
    ),
    (
        "Precast Box Culvert 900×600",
        "Drainage",
        "m",
        "380",
        "StressCrete",
        "AS/NZS 4058",
        "0.42",
    ),
    (
        "Barrier W-Beam Guardrail",
        "Safety",
        "m",
        "65",
        "Armco Superlite",
        "MASH TL3",
        "0.15",
    ),
    (
        "LED Road Light 150W",
        "Electrical",
        "unit",
        "1250",
        "Thorn Lighting",
        "IP66",
        "0.18",
    ),
    (
        "Traffic Signal Controller",
        "Electrical",
        "unit",
        "8400",
        "SWARCO",
        "Type T",
        "0.08",
    ),
    (
        "Epoxy Resin Anchor Grout",
        "Chemicals",
        "kg",
        "22",
        "Ramset",
        "HY-200",
        "0.04",
    ),
    (
        "Drainage Channel (ACO Drain)",
        "Drainage",
        "m",
        "95",
        "ACO NZ",
        "Multiline",
        "0.11",
    ),
    (
        "Expansion Joint (modular)",
        "Bridge",
        "m",
        "1850",
        "Mageba",
        "Type LR",
        "0.22",
    ),
    (
        "Bridge Bearing (elastomeric)",
        "Bridge",
        "unit",
        "3200",
        "Freyssinet NZ",
        "Type B",
        "0.28",
    ),
    (
        "Painted Road Markings (white)",
        "Road Marking",
        "m",
        "1.80",
        "Roadmarkers NZ",
        "ThermoPlastic",
        "0.003",
    ),
];

async fn seed_materials(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
) -> ApiResult<usize> {
    for (name, category, unit, cost, supplier, grade, carbon) in MATERIALS {
        sqlx::query(
            "INSERT INTO materials (organisation_id, name, category, unit, unit_cost, supplier, \
             grade, carbon_footprint, availability) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'in_stock')",
        )
        .bind(org_id)
        .bind(name)
        .bind(category)
        .bind(unit)
        .bind(dec(cost))
        .bind(supplier)
        .bind(grade)
        .bind(dec(carbon))
        .execute(&mut **tx)
        .await?;
    }
    Ok(MATERIALS.len())
}

fn task_seeds() -> Vec<Vec<TaskSeed>> {
    use TaskSeed as T;
    let t = |name, s, e, progress, status, assignee| T {
        name,
        start: s,
        end: e,
        progress,
        status,
        assignee,
    };
    vec![
        vec![
            t(
                "Geotechnical Investigation",
                date(2024, 3, 1),
                date(2024, 4, 15),
                100,
                "completed",
                "Geotech Team",
            ),
            t(
                "Preliminary Design",
                date(2024, 4, 1),
                date(2024, 6, 30),
                100,
                "completed",
                "Lead Engineer",
            ),
            t(
                "Resource Consent Application",
                date(2024, 5, 15),
                date(2024, 9, 30),
                100,
                "completed",
                "Environmental Lead",
            ),
            t(
                "Detailed Design",
                date(2024, 7, 1),
                date(2024, 12, 31),
                100,
                "completed",
                "Design Team",
            ),
            t(
                "Pier Foundation Works",
                date(2025, 1, 15),
                date(2025, 6, 30),
                80,
                "in_progress",
                "Civil Contractor",
            ),
            t(
                "Steel Fabrication",
                date(2025, 3, 1),
                date(2025, 9, 30),
                55,
                "in_progress",
                "Pacific Steel",
            ),
            t(
                "Deck Formwork & Concreting",
                date(2025, 7, 1),
                date(2026, 1, 31),
                10,
                "in_progress",
                "Civil Contractor",
            ),
            t(
                "Active Transport Path",
                date(2025, 10, 1),
                date(2026, 4, 30),
                0,
                "not_started",
                "Civil Contractor",
            ),
            t(
                "Traffic Management & Commissioning",
                date(2026, 5, 1),
                date(2026, 6, 30),
                0,
                "not_started",
                "Traffic Mgmt Team",
            ),
        ],
        vec![
            t(
                "Site Investigation & Survey",
                date(2024, 6, 1),
                date(2024, 7, 15),
                100,
                "completed",
                "Survey Team",
            ),
            t(
                "Concept Design",
                date(2024, 7, 1),
                date(2024, 9, 30),
                100,
                "completed",
                "Process Engineer",
            ),
            t(
                "Resource Consent",
                date(2024, 9, 1),
                date(2025, 2, 28),
                60,
                "in_progress",
                "Environmental Lead",
            ),
            t(
                "Detailed Design",
                date(2024, 10, 1),
                date(2025, 4, 30),
                30,
                "in_progress",
                "Design Team",
            ),
            t(
                "Procurement — Long Lead Items",
                date(2025, 1, 1),
                date(2025, 6, 30),
                0,
                "not_started",
                "Procurement Manager",
            ),
            t(
                "Civil Works",
                date(2025, 6, 1),
                date(2025, 10, 31),
                0,
                "not_started",
                "Civil Contractor",
            ),
            t(
                "Mechanical & Electrical Install",
                date(2025, 9, 1),
                date(2025, 12, 15),
                0,
                "not_started",
                "M&E Contractor",
            ),
            t(
                "Commissioning & Handover",
                date(2025, 12, 1),
                date(2025, 12, 31),
                0,
                "not_started",
                "Project Manager",
            ),
        ],
        vec![
            t(
                "Pavement Condition Survey",
                date(2025, 1, 15),
                date(2025, 2, 15),
                100,
                "completed",
                "Survey Team",
            ),
            t(
                "Design & Specification",
                date(2025, 2, 1),
                date(2025, 3, 31),
                100,
                "completed",
                "Pavement Engineer",
            ),
            t(
                "Contractor Procurement",
                date(2025, 3, 15),
                date(2025, 4, 30),
                100,
                "completed",
                "Project Manager",
            ),
            t(
                "Zone 1 — FDR & Reseal",
                date(2025, 5, 1),
                date(2025, 6, 15),
                100,
                "completed",
                "Fulton Hogan",
            ),
            t(
                "Zone 2 — FDR & Reseal",
                date(2025, 6, 1),
                date(2025, 7, 15),
                100,
                "completed",
                "Fulton Hogan",
            ),
            t(
                "Zone 3 — FDR & Reseal",
                date(2025, 7, 1),
                date(2025, 8, 15),
                100,
                "completed",
                "Downer NZ",
            ),
            t(
                "Road Marking & Reinstatement",
                date(2025, 8, 1),
                date(2025, 8, 30),
                100,
                "completed",
                "Roadmarkers NZ",
            ),
        ],
        vec![
            t(
                "Preliminary Route Investigation",
                date(2025, 9, 1),
                date(2025, 10, 31),
                0,
                "not_started",
                "Lead Engineer",
            ),
            t(
                "Stakeholder Consultation",
                date(2025, 10, 1),
                date(2025, 12, 31),
                0,
                "not_started",
                "Project Manager",
            ),
            t(
                "Environmental Impact Assessment",
                date(2025, 11, 1),
                date(2026, 3, 31),
                0,
                "not_started",
                "Environmental Lead",
            ),
            t(
                "Preliminary Design",
                date(2026, 1, 1),
                date(2026, 6, 30),
                0,
                "not_started",
                "Design Team",
            ),
            t(
                "Resource Consent",
                date(2026, 4, 1),
                date(2026, 9, 30),
                0,
                "not_started",
                "Environmental Lead",
            ),
        ],
    ]
}

async fn seed_tasks(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
    projects: &[Uuid],
) -> ApiResult<()> {
    for (project_id, tasks) in projects.iter().zip(task_seeds()) {
        for task in tasks {
            let duration = (task.end - task.start).num_days() as i32;
            sqlx::query(
                "INSERT INTO schedule_tasks (project_id, organisation_id, name, start_date, end_date, \
                 duration, progress, status, dependencies, assignee) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            )
            .bind(project_id)
            .bind(org_id)
            .bind(task.name)
            .bind(task.start)
            .bind(task.end)
            .bind(duration)
            .bind(task.progress)
            .bind(task.status)
            .bind(Vec::<String>::new())
            .bind(task.assignee)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

fn estimate_seeds() -> Vec<Vec<EstimateSeed>> {
    let e = |description, quantity, unit, rate, category| EstimateSeed {
        description,
        quantity,
        unit,
        rate,
        category,
    };
    vec![
        vec![
            e(
                "Structural Steel Supply & Fabrication",
                "850",
                "tonne",
                "2850",
                "Materials",
            ),
            e("Reinforcing Bar HD16", "420", "tonne", "1650", "Materials"),
            e(
                "Pier Foundation Concrete 40 MPa",
                "1200",
                "m³",
                "215",
                "Materials",
            ),
            e("Deck Concrete 40 MPa", "3500", "m³", "215", "Materials"),
            e(
                "Bridge Bearings (elastomeric)",
                "48",
                "unit",
                "3200",
                "Equipment",
            ),
            e("Expansion Joints (modular)", "80", "m", "1850", "Equipment"),
            e("Guardrail W-Beam", "1200", "m", "65", "Materials"),
            e("LED Road Lighting", "36", "unit", "1250", "Electrical"),
            e(
                "Traffic Signal Controllers",
                "4",
                "unit",
                "8400",
                "Electrical",
            ),
            e(
                "Active Transport Path Surfacing",
                "4800",
                "m²",
                "55",
                "Civil Works",
            ),
            e(
                "Traffic Management (months)",
                "28",
                "month",
                "45000",
                "Preliminaries",
            ),
            e(
                "Project Management",
                "1",
                "lump",
                "2200000",
                "Preliminaries",
            ),
            e(
                "Consenting & Investigation",
                "1",
                "lump",
                "480000",
                "Professional Fees",
            ),
            e(
                "Detailed Design & Engineering",
                "1",
                "lump",
                "1850000",
                "Professional Fees",
            ),
            e("Contingency (10%)", "1", "lump", "4750000", "Contingency"),
        ],
        vec![
            e(
                "Primary Treatment — Screens & Grit",
                "1",
                "lump",
                "1800000",
                "Civil Works",
            ),
            e(
                "Secondary Treatment — Bioreactors",
                "1",
                "lump",
                "6200000",
                "Civil Works",
            ),
            e(
                "HDPE Pipe DN600 (outfall upgrade)",
                "420",
                "m",
                "245",
                "Materials",
            ),
            e(
                "Mechanical & Electrical Package",
                "1",
                "lump",
                "4500000",
                "Mechanical",
            ),
            e(
                "SCADA & Instrumentation",
                "1",
                "lump",
                "950000",
                "Electrical",
            ),
            e("Site Civil Works", "1", "lump", "2100000", "Civil Works"),
            e(
                "Environmental Consenting",
                "1",
                "lump",
                "320000",
                "Professional Fees",
            ),
            e(
                "Detailed Design",
                "1",
                "lump",
                "1100000",
                "Professional Fees",
            ),
            e(
                "Commissioning & Testing",
                "1",
                "lump",
                "450000",
                "Preliminaries",
            ),
            e("Contingency (15%)", "1", "lump", "2250000", "Contingency"),
        ],
        vec![
            e(
                "Full-Depth Reclamation Works",
                "14000",
                "m²",
                "185",
                "Civil Works",
            ),
            e(
                "Asphalt AC20 Basecourse",
                "3200",
                "tonne",
                "125",
                "Materials",
            ),
            e(
                "Asphalt AC14 Wearing Course",
                "2800",
                "tonne",
                "135",
                "Materials",
            ),
            e("Crushed Aggregate (GAP40)", "4500", "m³", "48", "Materials"),
            e("Drainage Reinstatement", "850", "m", "95", "Civil Works"),
            e(
                "Road Marking — Thermoplastic",
                "8500",
                "m",
                "1.80",
                "Road Marking",
            ),
            e("Traffic Management", "1", "lump", "320000", "Preliminaries"),
            e("Project Management", "1", "lump", "195000", "Preliminaries"),
        ],
        vec![
            e(
                "Route Investigation & Survey",
                "1",
                "lump",
                "380000",
                "Professional Fees",
            ),
            e(
                "Environmental Impact Assessment",
                "1",
                "lump",
                "520000",
                "Professional Fees",
            ),
            e(
                "Preliminary Design",
                "1",
                "lump",
                "750000",
                "Professional Fees",
            ),
            e(
                "Stakeholder & Community Engagement",
                "1",
                "lump",
                "210000",
                "Preliminaries",
            ),
            e(
                "Contingency (20% — early stage)",
                "1",
                "lump",
                "3700000",
                "Contingency",
            ),
        ],
    ]
}

async fn seed_estimates(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
    projects: &[Uuid],
) -> ApiResult<()> {
    for (project_id, items) in projects.iter().zip(estimate_seeds()) {
        for item in items {
            let quantity = dec(item.quantity);
            let rate = dec(item.rate);
            sqlx::query(
                "INSERT INTO estimate_items (project_id, organisation_id, description, quantity, unit, \
                 rate, amount, category) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(project_id)
            .bind(org_id)
            .bind(item.description)
            .bind(quantity)
            .bind(item.unit)
            .bind(rate)
            .bind(quantity * rate)
            .bind(item.category)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

/// Line-item JSON as the purchase-order and BOM readers expect it.
fn po_lines(items: &[PoLine]) -> (Decimal, Value) {
    let mut total = Decimal::ZERO;
    let mut lines = Vec::new();
    for (desc, qty, unit, rate) in items {
        let (q, r) = (dec(qty), dec(rate));
        total += q * r;
        lines.push(json!({
            "description": desc,
            "quantity": q.to_string().parse::<f64>().unwrap_or(0.0),
            "unit": unit,
            "rate": r.to_string().parse::<f64>().unwrap_or(0.0),
            "amount": (q * r).to_string().parse::<f64>().unwrap_or(0.0),
        }));
    }
    (total, Value::Array(lines))
}

async fn seed_purchase_orders(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
    user_id: Uuid,
    projects: &[Uuid],
) -> ApiResult<()> {
    // (project index, PO number, supplier, status, lines)
    let orders: &[(usize, &str, &str, &str, &[PoLine])] = &[
        (
            0,
            "PO-2024-0011",
            "Pacific Steel NZ Ltd",
            "approved",
            &[
                ("Structural Steel Grade 300", "850", "tonne", "2850"),
                ("Reinforcing Bar HD16", "420", "tonne", "1650"),
            ],
        ),
        (
            0,
            "PO-2024-0022",
            "Freyssinet NZ",
            "approved",
            &[
                ("Elastomeric Bridge Bearings", "48", "unit", "3200"),
                ("Modular Expansion Joints", "80", "m", "1850"),
            ],
        ),
        (
            0,
            "PO-2024-0033",
            "Thorn Lighting NZ",
            "pending",
            &[
                ("LED Road Light 150W (IP66)", "36", "unit", "1250"),
                ("Traffic Signal Controller", "4", "unit", "8400"),
            ],
        ),
        (
            1,
            "PO-2024-0041",
            "Iplex Pipelines",
            "approved",
            &[
                ("HDPE Pipe DN600 PN10", "420", "m", "245"),
                ("HDPE Pipe DN300 PN12.5", "180", "m", "88"),
            ],
        ),
        (
            1,
            "PO-2024-0052",
            "SWARCO Australia",
            "draft",
            &[("SCADA RTU Controllers", "3", "unit", "28000")],
        ),
        (
            2,
            "PO-2025-0061",
            "Fulton Hogan Ltd",
            "invoiced",
            &[
                ("Asphalt AC14 Wearing Course", "1600", "tonne", "135"),
                ("Asphalt AC20 Basecourse", "1900", "tonne", "125"),
            ],
        ),
        (
            2,
            "PO-2025-0072",
            "Roadmarkers NZ",
            "paid",
            &[("Thermoplastic Road Marking", "8500", "m", "1.80")],
        ),
    ];
    for (project, number, supplier, status, lines) in orders {
        let (total, line_items) = po_lines(lines);
        sqlx::query(
            "INSERT INTO purchase_orders (project_id, organisation_id, po_number, supplier_name, status, \
             total_value, line_items, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(projects[*project])
        .bind(org_id)
        .bind(number)
        .bind(supplier)
        .bind(status)
        .bind(total)
        .bind(line_items)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn seed_boms(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
    projects: &[Uuid],
) -> ApiResult<()> {
    // (project index, title, lines)
    let boms: &[(usize, &str, &[BomLine])] = &[
        (
            0,
            "Bridge Superstructure BOM",
            &[
                (
                    "Structural Steel Grade 300",
                    "Main girders & cross-beams",
                    "850",
                    "tonne",
                    "2850",
                ),
                (
                    "Reinforcing Bar HD16",
                    "Deck slab reinforcement",
                    "420",
                    "tonne",
                    "1650",
                ),
                (
                    "Ready-Mix Concrete 40 MPa",
                    "Bridge deck concrete",
                    "3500",
                    "m³",
                    "215",
                ),
                (
                    "Expansion Joint (modular)",
                    "End & intermediate joints",
                    "80",
                    "m",
                    "1850",
                ),
                (
                    "Bridge Bearing (elastomeric)",
                    "Main pier bearings",
                    "48",
                    "unit",
                    "3200",
                ),
                (
                    "Epoxy Resin Anchor Grout",
                    "Anchor bolt installation",
                    "2400",
                    "kg",
                    "22",
                ),
            ],
        ),
        (
            1,
            "Treatment Plant Equipment BOM",
            &[
                ("HDPE Pipe DN600", "Outfall rising main", "420", "m", "245"),
                (
                    "HDPE Pipe DN300",
                    "Internal process pipework",
                    "850",
                    "m",
                    "88",
                ),
                (
                    "Precast Concrete Panels",
                    "Tank wall cladding",
                    "1200",
                    "m²",
                    "420",
                ),
                (
                    "Ready-Mix Concrete 30 MPa",
                    "Foundations & slabs",
                    "600",
                    "m³",
                    "195",
                ),
                (
                    "Geotextile Fabric",
                    "Sub-base separation layer",
                    "2500",
                    "m²",
                    "3.20",
                ),
            ],
        ),
        (
            2,
            "Road Rehabilitation Materials BOM",
            &[
                (
                    "Asphalt AC20 (Basecourse)",
                    "New basecourse layer",
                    "3200",
                    "tonne",
                    "125",
                ),
                (
                    "Asphalt AC14 (Wearing Course)",
                    "Wearing course",
                    "2800",
                    "tonne",
                    "135",
                ),
                (
                    "Crushed Aggregate (GAP 40)",
                    "FDR stabilisation",
                    "4500",
                    "m³",
                    "48",
                ),
                (
                    "Drainage Channel (ACO Drain)",
                    "Kerb & channel drainage",
                    "850",
                    "m",
                    "95",
                ),
                (
                    "Painted Road Markings (white)",
                    "Lane & edge markings",
                    "8500",
                    "m",
                    "1.80",
                ),
            ],
        ),
    ];
    for (project, title, lines) in boms {
        let mut total = Decimal::ZERO;
        let mut items = Vec::new();
        for (material, desc, qty, unit, rate) in lines.iter() {
            let (q, r) = (dec(qty), dec(rate));
            total += q * r;
            items.push(json!({
                "material": material,
                "description": desc,
                "quantity": q.to_string().parse::<f64>().unwrap_or(0.0),
                "unit": unit,
                "rate": r.to_string().parse::<f64>().unwrap_or(0.0),
                "total": (q * r).to_string().parse::<f64>().unwrap_or(0.0),
            }));
        }
        sqlx::query(
            "INSERT INTO bills_of_materials (project_id, organisation_id, title, line_items, total_value) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(projects[*project])
        .bind(org_id)
        .bind(title)
        .bind(Value::Array(items))
        .bind(total)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn seed_reports(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: Uuid,
    user_id: Uuid,
    projects: &[Uuid],
) -> ApiResult<()> {
    // (project index or None for portfolio, title, type, status)
    let reports: &[(Option<usize>, &str, &str, &str)] = &[
        (
            Some(0),
            "Auckland Harbour Bridge — Monthly Progress Report",
            "progress",
            "published",
        ),
        (
            Some(0),
            "Auckland Harbour Bridge — Cost Report #4",
            "cost",
            "published",
        ),
        (
            Some(1),
            "Moa Point WWTP — Feasibility Assessment",
            "feasibility",
            "published",
        ),
        (
            Some(1),
            "Moa Point WWTP — Design Review Report",
            "design",
            "draft",
        ),
        (
            Some(2),
            "CBD Road Rehab — Completion Report",
            "completion",
            "published",
        ),
        (
            Some(2),
            "CBD Road Rehab — As-Built Survey",
            "as_built",
            "published",
        ),
        (
            Some(3),
            "Hamilton Ring Road Stg3 — Options Analysis",
            "feasibility",
            "draft",
        ),
        (
            None,
            "Quarterly Portfolio Performance Report Q2 2025",
            "portfolio",
            "published",
        ),
    ];
    for (project, title, report_type, status) in reports {
        sqlx::query(
            "INSERT INTO generated_reports (project_id, organisation_id, title, report_type, status, \
             format, content, created_by) VALUES ($1, $2, $3, $4, $5, 'json', $6, $7)",
        )
        .bind(project.map(|i| projects[i]))
        .bind(org_id)
        .bind(title)
        .bind(report_type)
        .bind(status)
        .bind(json!({"summary": format!("Auto-generated {report_type} report for demo purposes.")}))
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn seed_notifications(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    projects: &[Uuid],
) -> ApiResult<()> {
    // (type, project index, title, content, is_read)
    let notifications: &[(&str, Option<usize>, &str, &str, bool)] = &[
        (
            "project_update",
            Some(0),
            "Harbour Bridge — pier works on track",
            "Pier foundation works are 80% complete and on schedule.",
            false,
        ),
        (
            "budget_alert",
            Some(0),
            "Budget threshold reached — Bridge project",
            "The Auckland Harbour Bridge project has consumed 72% of its approved budget.",
            false,
        ),
        (
            "task_due",
            Some(1),
            "Resource Consent deadline in 14 days",
            "The resource consent for Moa Point WWTP is due by end of month.",
            true,
        ),
        (
            "project_update",
            Some(2),
            "CBD Road Rehab — project completed",
            "All works on the Christchurch CBD Road Rehabilitation are complete.",
            true,
        ),
        (
            "mention",
            Some(3),
            "You were mentioned in Hamilton Ring Road",
            "@Demo User please review the updated options analysis document.",
            false,
        ),
        (
            "report_ready",
            None,
            "Q2 Portfolio Report is ready",
            "Your quarterly portfolio performance report has been generated and is ready to view.",
            true,
        ),
    ];
    for (kind, project, title, content, is_read) in notifications {
        sqlx::query(
            "INSERT INTO notifications (user_id, project_id, notification_type, title, content, is_read, \
             sent_email, sent_push) VALUES ($1, $2, $3, $4, $5, $6, FALSE, FALSE)",
        )
        .bind(user_id)
        .bind(project.map(|i| projects[i]))
        .bind(kind)
        .bind(title)
        .bind(content)
        .bind(is_read)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
