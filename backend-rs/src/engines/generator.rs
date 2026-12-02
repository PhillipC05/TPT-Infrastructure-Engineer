//! Parametric design generation: preliminary sizing of a few common structures.
//!
//! From a template and its parameters this produces three alternatives (economy, balanced,
//! robust). For each one it builds the geometry once (a 2D section and plan, and a 3D model made
//! of extruded profiles), takes the quantities from that same geometry, prices them from the
//! materials catalogue, runs a simplified stability or bearing check, and then runs the AS/NZS
//! compliance rules from [`compliance`].
//!
//! This is preliminary sizing to compare options. It is not a structural design: the results need
//! a chartered engineer's design and sign-off before anything is built. The assumptions are
//! returned with every result so the screen can show them.
//!
//! Coordinates are in metres. Sections use (x, y) with y up. Plans use (x, y) with y along the
//! length. A 3D "prism" is an (x, y) profile extruded along z.

use serde_json::{Value, json};

use crate::engines::{compliance, materials};
use crate::util::{round_to, value_to_f64};

type Pt = [f64; 2];

const CONCRETE: &str = "conc_25mpa";
const REBAR: &str = "steel_rebar_16mm";
const AGGREGATE: &str = "aggregate_gap20";

// Rates that are not in the materials catalogue. Indicative NZ rates on the same basis as the
// catalogue (mid-2026), for comparing options, not for tendering.
const EXCAVATION_RATE: f64 = 35.0; // $/m³
const FORMWORK_RATE: f64 = 85.0; // $/m²
const CONCRETE_PLACE_RATE: f64 = 60.0; // $/m³, pump, place and finish
const REBAR_FIX_RATE: f64 = 1.8; // $/kg
const GABION_RATE: f64 = 180.0; // $/m³ supply and fill
const GABION_DENSITY: f64 = 1700.0; // kg/m³ including voids
const GABION_UNIT_WEIGHT: f64 = 17.0; // kN/m³
const CONCRETE_UNIT_WEIGHT: f64 = 24.0; // kN/m³
const WATER_UNIT_WEIGHT: f64 = 9.81; // kN/m³

pub const DISCLAIMER: &str = "Preliminary sizing for comparing options. This is not a structural \
design: a chartered engineer must design and sign off the structure before construction.";

// ---------------------------------------------------------------------------
// Parameter helpers
// ---------------------------------------------------------------------------

fn number(
    p: &Value,
    key: &str,
    default: f64,
    min: f64,
    max: f64,
    label: &str,
) -> Result<f64, String> {
    let v = match p.get(key) {
        None | Some(Value::Null) => default,
        Some(raw) => value_to_f64(Some(raw)).ok_or_else(|| format!("{label} must be a number"))?,
    };
    if !v.is_finite() || v < min || v > max {
        return Err(format!("{label} must be between {min} and {max}"));
    }
    Ok(v)
}

fn text<'a>(p: &'a Value, key: &str, default: &'a str) -> &'a str {
    p.get(key).and_then(Value::as_str).unwrap_or(default)
}

fn flag(p: &Value, key: &str, default: bool) -> bool {
    p.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// Rounds up to a multiple of `step` (member sizes are specified in whole 25 or 50 mm steps).
fn round_up(value: f64, step: f64) -> f64 {
    ((value / step) - 1e-9).ceil() * step
}

fn area(poly: &[Pt]) -> f64 {
    let mut sum = 0.0;
    for i in 0..poly.len() {
        let [x1, y1] = poly[i];
        let [x2, y2] = poly[(i + 1) % poly.len()];
        sum += x1 * y2 - x2 * y1;
    }
    sum.abs() / 2.0
}

// ---------------------------------------------------------------------------
// Geometry output
// ---------------------------------------------------------------------------

fn polygon(points: &[Pt], material: &str, label: &str) -> Value {
    json!({"kind": "polygon", "points": points, "material": material, "label": label})
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

fn line(from: Pt, to: Pt, style: &str) -> Value {
    json!({"kind": "line", "from": from, "to": to, "style": style})
}

fn dimension(from: Pt, to: Pt, text: &str, offset: f64) -> Value {
    json!({"kind": "dimension", "from": from, "to": to, "text": text, "offset": offset})
}

fn label(at: Pt, text: &str) -> Value {
    json!({"kind": "text", "at": at, "text": text})
}

fn prism(profile: &[Pt], length: f64, material: &str, name: &str, opacity: f64) -> Value {
    prism_at(profile, 0.0, length, material, name, opacity)
}

/// A prism whose profile sits in x-y and runs from `z0` for `length` along z.
fn prism_at(
    profile: &[Pt],
    z0: f64,
    length: f64,
    material: &str,
    name: &str,
    opacity: f64,
) -> Value {
    json!({
        "kind": "prism", "profile": profile, "z0": z0, "length": length,
        "material": material, "label": name, "opacity": opacity,
    })
}

/// A circle as a polygon, for pipe sections.
fn circle(centre: Pt, radius: f64, sides: usize) -> Vec<Pt> {
    (0..sides)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / sides as f64;
            [centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]
        })
        .collect()
}

/// Extrudes every polygon of a section along z, so the 3D model is the section itself.
fn extrude_section(section: &[Value], length: f64) -> Vec<Value> {
    section
        .iter()
        .filter(|s| s["kind"] == "polygon")
        .map(|s| {
            let material = s["material"].as_str().unwrap_or("concrete");
            let opacity = if material == "soil" { 0.25 } else { 1.0 };
            json!({
                "kind": "prism", "profile": s["points"], "z0": 0.0, "length": length,
                "material": material, "label": s["label"], "opacity": opacity,
            })
        })
        .collect()
}

fn prism_with_hole(profile: &[Pt], hole: &[Pt], length: f64, material: &str, name: &str) -> Value {
    json!({
        "kind": "prism", "profile": profile, "holes": [hole], "z0": 0.0, "length": length,
        "material": material, "label": name, "opacity": 1.0,
    })
}

fn metres(v: f64) -> String {
    format!("{v:.2} m")
}

// ---------------------------------------------------------------------------
// Quantities, cost and carbon
// ---------------------------------------------------------------------------

#[derive(Default, Clone)]
struct Quantities {
    concrete_m3: f64,
    rebar_kg: f64,
    formwork_m2: f64,
    excavation_m3: f64,
    aggregate_m3: f64,
    gabion_m3: f64,
    /// Pavement basecourse and subbase (aggregate), for roads.
    pavement_m3: f64,
    asphalt_m3: f64,
    /// Pipe length and bore for stormwater pipelines. Pipe supply is priced per metre by bore.
    pipe_m: f64,
    pipe_bore_mm: u32,
    /// Concrete in pipes and manholes. It counts towards carbon only, as the supply rate covers the cost.
    pipe_concrete_m3: f64,
    manholes: u32,
    /// Topsoil and grass to pond batters.
    grassing_m2: f64,
    /// Timber poles and lagging, for timber walls.
    timber_m3: f64,
    /// Steel sheet piling, soldier piles, soil nail bars and reinforcement, for steel-based walls.
    sheet_steel_kg: f64,
    /// Vinyl sheet piling face area.
    vinyl_m2: f64,
    /// Geogrid reinforcement area, for MSE walls.
    geogrid_m2: f64,
}

impl Quantities {
    fn to_json(&self) -> Value {
        json!({
            "concrete_m3": round_to(self.concrete_m3, 2),
            "reinforcement_kg": round_to(self.rebar_kg, 0),
            "formwork_m2": round_to(self.formwork_m2, 1),
            "excavation_m3": round_to(self.excavation_m3, 1),
            "drainage_aggregate_m3": round_to(self.aggregate_m3, 1),
            "gabion_fill_m3": round_to(self.gabion_m3, 1),
            "pavement_aggregate_m3": round_to(self.pavement_m3, 1),
            "asphalt_m3": round_to(self.asphalt_m3, 1),
            "pipe_m": round_to(self.pipe_m, 1),
            "manholes": self.manholes,
            "grassing_m2": round_to(self.grassing_m2, 1),
            "timber_m3": round_to(self.timber_m3, 2),
            "sheet_steel_kg": round_to(self.sheet_steel_kg, 0),
            "vinyl_m2": round_to(self.vinyl_m2, 1),
            "geogrid_m2": round_to(self.geogrid_m2, 1),
        })
    }
}

struct Costing {
    lines: Vec<Value>,
    total: f64,
    carbon_kg: f64,
}

fn price(q: &Quantities) -> Costing {
    let (conc_rate, conc_density, conc_carbon) =
        materials::rate(CONCRETE).unwrap_or((345.0, 2400.0, 0.19));
    let (steel_rate, _, steel_carbon) = materials::rate(REBAR).unwrap_or((3.2, 7850.0, 2.1));
    let (agg_rate_t, agg_density, agg_carbon) =
        materials::rate(AGGREGATE).unwrap_or((42.0, 2000.0, 0.03));
    let agg_rate_m3 = agg_rate_t * agg_density / 1000.0;

    let items: [(&str, f64, &str, f64); 7] = [
        ("Concrete supply (25 MPa)", q.concrete_m3, "m³", conc_rate),
        (
            "Concrete place and finish",
            q.concrete_m3,
            "m³",
            CONCRETE_PLACE_RATE,
        ),
        ("Reinforcing steel supply", q.rebar_kg, "kg", steel_rate),
        ("Reinforcing steel fix", q.rebar_kg, "kg", REBAR_FIX_RATE),
        ("Formwork", q.formwork_m2, "m²", FORMWORK_RATE),
        ("Excavation", q.excavation_m3, "m³", EXCAVATION_RATE),
        (
            "Drainage aggregate (GAP20)",
            q.aggregate_m3,
            "m³",
            agg_rate_m3,
        ),
    ];
    let mut lines = Vec::new();
    let mut total = 0.0;
    for (item, qty, unit, rate) in items {
        if qty <= 0.0 {
            continue;
        }
        let amount = qty * rate;
        total += amount;
        lines.push(json!({
            "item": item, "quantity": round_to(qty, 2), "unit": unit,
            "rate": round_to(rate, 2), "amount": round_to(amount, 2),
        }));
    }
    if q.gabion_m3 > 0.0 {
        let amount = q.gabion_m3 * GABION_RATE;
        total += amount;
        lines.push(json!({
            "item": "Gabion baskets and fill", "quantity": round_to(q.gabion_m3, 2), "unit": "m³",
            "rate": GABION_RATE, "amount": round_to(amount, 2),
        }));
    }

    let extras: [(String, f64, &str, f64); 9] = [
        (
            format!("Concrete pipe supply DN{}", q.pipe_bore_mm),
            q.pipe_m,
            "m",
            pipe_rate(q.pipe_bore_mm),
        ),
        (
            "Manholes, supply and install".to_string(),
            q.manholes as f64,
            "each",
            MANHOLE_RATE,
        ),
        (
            "Pavement basecourse and subbase (GAP20)".to_string(),
            q.pavement_m3,
            "m³",
            agg_rate_m3,
        ),
        (
            "Asphalt surfacing (hot mix)".to_string(),
            q.asphalt_m3 * ASPHALT_DENSITY / 1000.0,
            "t",
            ASPHALT_RATE_T,
        ),
        (
            "Topsoil and grass to batters".to_string(),
            q.grassing_m2,
            "m²",
            GRASS_RATE,
        ),
        (
            "Timber poles and lagging, supply".to_string(),
            q.timber_m3,
            "m³",
            TIMBER_RATE,
        ),
        (
            "Steel sheet piling, supply and drive".to_string(),
            q.sheet_steel_kg,
            "kg",
            SHEET_STEEL_RATE,
        ),
        (
            "Vinyl sheet piling, supply and drive".to_string(),
            q.vinyl_m2,
            "m²",
            VINYL_RATE_M2,
        ),
        (
            "Geogrid reinforcement, supply and install".to_string(),
            q.geogrid_m2,
            "m²",
            GEOGRID_RATE_M2,
        ),
    ];
    for (item, qty, unit, rate) in extras {
        if qty <= 0.0 {
            continue;
        }
        let amount = qty * rate;
        total += amount;
        lines.push(json!({
            "item": item, "quantity": round_to(qty, 2), "unit": unit,
            "rate": round_to(rate, 2), "amount": round_to(amount, 2),
        }));
    }

    let carbon_kg = q.concrete_m3 * conc_density * conc_carbon
        + q.rebar_kg * steel_carbon
        + q.aggregate_m3 * agg_density * agg_carbon
        + q.gabion_m3 * GABION_DENSITY * agg_carbon
        + q.pipe_concrete_m3 * conc_density * conc_carbon
        + q.pavement_m3 * agg_density * agg_carbon
        + q.asphalt_m3 * ASPHALT_DENSITY * ASPHALT_CARBON
        + q.sheet_steel_kg * steel_carbon;

    Costing {
        lines,
        total,
        carbon_kg,
    }
}

// ---------------------------------------------------------------------------
// One built alternative
// ---------------------------------------------------------------------------

struct ExtraCheck {
    code: &'static str,
    name: &'static str,
    standard: &'static str,
    ok: bool,
    message: String,
    value: f64,
    limit: f64,
}

struct Built {
    name: &'static str,
    variant: &'static str,
    /// Every parameter the design used, including the dimensions chosen for this alternative.
    params: Value,
    /// What the compliance rules read.
    compliance_params: Value,
    section2d: Vec<Value>,
    plan2d: Vec<Value>,
    model3d: Vec<Value>,
    quantities: Quantities,
    analysis: Value,
    /// Ratio of capacity to demand (1.0 just meets the requirement), when the design is analysed.
    margin: Option<f64>,
    extra_checks: Vec<ExtraCheck>,
}

fn bounds(shapes: &[Value]) -> Value {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut take = |p: &Value| {
        if let (Some(x), Some(y)) = (
            p.get(0).and_then(Value::as_f64),
            p.get(1).and_then(Value::as_f64),
        ) {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    };
    for s in shapes {
        if let Some(points) = s.get("points").and_then(Value::as_array) {
            points.iter().for_each(&mut take);
        }
        for key in ["from", "to"] {
            if let Some(p) = s.get(key) {
                take(p);
            }
        }
    }
    if x0 > x1 {
        return json!({"min": [0.0, 0.0], "max": [1.0, 1.0]});
    }
    json!({"min": [x0, y0], "max": [x1, y1]})
}

// ---------------------------------------------------------------------------
// Retaining wall
// ---------------------------------------------------------------------------

struct Soil {
    phi_deg: f64,
    unit_weight: f64,
    bearing_kpa: f64,
}

fn soil(kind: &str) -> Result<Soil, String> {
    match kind {
        "granular" => Ok(Soil {
            phi_deg: 34.0,
            unit_weight: 19.0,
            bearing_kpa: 200.0,
        }),
        "clay" => Ok(Soil {
            phi_deg: 22.0,
            unit_weight: 18.0,
            bearing_kpa: 100.0,
        }),
        "silt" => Ok(Soil {
            phi_deg: 28.0,
            unit_weight: 18.0,
            bearing_kpa: 120.0,
        }),
        "rock" => Ok(Soil {
            phi_deg: 40.0,
            unit_weight: 22.0,
            bearing_kpa: 600.0,
        }),
        other => Err(format!("Unknown backfill material '{other}'")),
    }
}

struct Stability {
    fs_overturning: f64,
    fs_sliding: f64,
    bearing_max_kpa: f64,
    eccentricity: f64,
    active_force_kn: f64,
}

/// Rankine active pressure on a vertical plane of height `ht`, with a uniform surcharge and an
/// optional water table at mid-height. `weights` are `(force kN/m, distance of its line of action
/// from the toe)`. Passive resistance in front of the wall is ignored, which is conservative.
fn stability(
    ht: f64,
    base_width: f64,
    weights: &[(f64, f64)],
    s: &Soil,
    surcharge: f64,
    water: bool,
) -> Stability {
    let phi = s.phi_deg.to_radians();
    let ka = (std::f64::consts::FRAC_PI_4 - phi / 2.0).tan().powi(2);

    let pa_soil = 0.5 * ka * s.unit_weight * ht * ht;
    let pa_surcharge = ka * surcharge * ht;
    let pw = if water {
        0.5 * WATER_UNIT_WEIGHT * (ht / 2.0).powi(2)
    } else {
        0.0
    };

    let overturning = pa_soil * ht / 3.0 + pa_surcharge * ht / 2.0 + pw * (ht / 2.0) / 3.0;
    let resisting: f64 = weights.iter().map(|(w, x)| w * x).sum();
    let vertical: f64 = weights.iter().map(|(w, _)| w).sum();
    let horizontal = pa_soil + pa_surcharge + pw;

    let mu = (2.0 * phi / 3.0).tan();
    let fs_overturning = if overturning > 0.0 {
        resisting / overturning
    } else {
        99.0
    };
    let fs_sliding = if horizontal > 0.0 {
        vertical * mu / horizontal
    } else {
        99.0
    };

    let x_bar = (resisting - overturning) / vertical;
    let eccentricity = base_width / 2.0 - x_bar;
    let bearing_max_kpa = if x_bar <= 0.0 {
        9999.0
    } else if eccentricity <= base_width / 6.0 {
        vertical / base_width * (1.0 + 6.0 * eccentricity / base_width)
    } else {
        2.0 * vertical / (3.0 * x_bar)
    };

    Stability {
        fs_overturning: fs_overturning.min(99.0),
        fs_sliding: fs_sliding.min(99.0),
        bearing_max_kpa: bearing_max_kpa.min(9999.0),
        eccentricity,
        active_force_kn: horizontal,
    }
}

// ---------------------------------------------------------------------------
// Cantilever walls: timber poles and steel sheet piles
// ---------------------------------------------------------------------------

const TIMBER_RATE: f64 = 1200.0; // $/m³ treated pine poles and lagging, indicative
const SHEET_STEEL_RATE: f64 = 3.5; // $/kg installed steel sheet piling, indicative
const TIMBER_FB_KPA: f64 = 12000.0; // allowable bending stress, treated pine, indicative
const STEEL_FY_KPA: f64 = 275000.0; // steel sheet piling yield strength
const STEEL_PHI: f64 = 0.9; // capacity factor for steel bending
const SHEET_KG_PER_M2_PER_CM3: f64 = 0.06; // wall mass per m² per cm³/m of section, indicative
const POLE_SPACING_M: f64 = 2.0;
const LAGGING_M: f64 = 0.05; // boards between poles
const POLE_DIAMETERS_MM: [u32; 5] = [200, 250, 300, 350, 400];
const SHEET_SECTIONS_CM3: [f64; 8] = [600.0, 800.0, 1000.0, 1200.0, 1500.0, 1800.0, 2200.0, 2600.0];
// Passive factor of safety, and the extra bending capacity each option adds.
const CANTILEVER_OPTIONS: [(&str, &str, f64, f64); 3] = [
    ("Economy", "economy", 1.5, 0.0),
    ("Balanced", "balanced", 2.0, 0.15),
    ("Robust", "robust", 2.5, 0.3),
];

/// Earth pressure coefficients (Rankine) for a friction angle in degrees.
fn earth_pressure_coefficients(phi_deg: f64) -> (f64, f64) {
    let phi = phi_deg.to_radians();
    let ka = (std::f64::consts::FRAC_PI_4 - phi / 2.0).tan().powi(2);
    let kp = (std::f64::consts::FRAC_PI_4 + phi / 2.0).tan().powi(2);
    (ka, kp)
}

/// Preliminary embedment for a cantilever wall. Passive resistance over the embedded depth d,
/// divided by the factor of safety, balances the active moment about the base. Solved by bisection.
fn cantilever_embedment(height: f64, soil: &Soil, surcharge: f64, passive_fs: f64) -> f64 {
    let (ka, kp) = earth_pressure_coefficients(soil.phi_deg);
    let g = soil.unit_weight;
    // Positive when the passive side can hold the active side.
    let balance = |d: f64| {
        let total = height + d;
        let resisting = kp / passive_fs * g * d.powi(3) / 6.0;
        let driving = ka * g * total.powi(3) / 6.0 + ka * surcharge * total.powi(2) / 2.0;
        resisting - driving
    };
    let (mut lo, mut hi) = (0.01_f64, 4.0 * height + 2.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if balance(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

const VINYL_SECTIONS_CM3: [f64; 6] = [300.0, 400.0, 500.0, 600.0, 800.0, 1000.0];
const VINYL_FB_KPA: f64 = 20000.0; // generic allowable bending stress for PVC sheet piling
const VINYL_RATE_M2: f64 = 60.0; // $/m² of wall face, installed, generic
const SOLDIER_SPACING_M: f64 = 2.5;
const PILE_KG_PER_M_PER_CM3: f64 = 0.1; // generic H-section mass per metre per cm³ of section modulus
const GEOGRID_RATE_M2: f64 = 25.0; // $/m², generic
const GEOGRID_T_ALLOW_KN_M: f64 = 40.0; // generic long-term geogrid strength, kN/m
const MSE_PULLOUT_FACTOR: f64 = 0.8; // generic pullout interaction factor
const FACING_THICKNESS_M: f64 = 0.15; // precast or cast facing panels, generic

/// A cantilever wall of timber poles, steel sheet piles, vinyl sheet piles or steel soldier piles.
/// Embedment balances passive resistance, divided by a factor of safety, against active earth
/// pressure (moment balance). The bending moment at dredge level sizes the section. Preliminary:
/// anchored walls, groundwater and deflection are not modelled. Vinyl and soldier pile values are
/// generic and need finetuning from manufacturer and design data.
fn cantilever_alternatives(
    material: &str,
    height: f64,
    length: f64,
    surcharge: f64,
    soil_kind: &str,
) -> Result<Vec<Built>, String> {
    let soil = soil(soil_kind)?;
    let (ka, _) = earth_pressure_coefficients(soil.phi_deg);
    // Bending moment at dredge level, kN·m per metre of wall (triangular earth load plus surcharge).
    let moment_per_m =
        ka * soil.unit_weight * height.powi(3) / 6.0 + ka * surcharge * height.powi(2) / 2.0;

    Ok(CANTILEVER_OPTIONS
        .into_iter()
        .map(|(name, variant, passive_fs, extra)| {
            let embed = round_up(cantilever_embedment(height, &soil, surcharge, passive_fs), 0.05).max(0.5);
            let total = height + embed;
            let (quantities, section_text, margin, section_json, mat, wall_label) = match material {
                "timber" => {
                    // Pole bending: the moment carried by one pole over its spacing.
                    let demand_per_pole = moment_per_m * POLE_SPACING_M;
                    let need_m3 = demand_per_pole / TIMBER_FB_KPA;
                    let need_d = (32.0 * need_m3 / std::f64::consts::PI).cbrt() * 1000.0 * (1.0 + extra);
                    let bore = POLE_DIAMETERS_MM
                        .iter()
                        .copied()
                        .find(|&d| f64::from(d) >= need_d)
                        .unwrap_or(POLE_DIAMETERS_MM[POLE_DIAMETERS_MM.len() - 1]);
                    let d_m = f64::from(bore) / 1000.0;
                    let z = std::f64::consts::PI * d_m.powi(3) / 32.0;
                    let margin = TIMBER_FB_KPA * z / demand_per_pole;
                    let pole_m3 = std::f64::consts::PI * (d_m / 2.0).powi(2) * total / POLE_SPACING_M * length;
                    let quantities = Quantities {
                        timber_m3: pole_m3 + length * height * LAGGING_M,
                        excavation_m3: length * total * 0.5,
                        ..Quantities::default()
                    };
                    (
                        quantities,
                        format!("{bore} mm poles at {POLE_SPACING_M:.1} m centres"),
                        margin,
                        json!({"pole_diameter_mm": bore, "pole_spacing_m": POLE_SPACING_M}),
                        "timber",
                        "Timber poles and lagging",
                    )
                }
                "vinyl" => {
                    let need_cm3 = moment_per_m / VINYL_FB_KPA * 1.0e6 * (1.0 + extra);
                    let section = VINYL_SECTIONS_CM3
                        .iter()
                        .copied()
                        .find(|&z| z >= need_cm3)
                        .unwrap_or(VINYL_SECTIONS_CM3[VINYL_SECTIONS_CM3.len() - 1]);
                    let margin = VINYL_FB_KPA * section / 1.0e6 / moment_per_m;
                    let quantities = Quantities {
                        vinyl_m2: length * total,
                        excavation_m3: length * 0.3 * 0.5,
                        ..Quantities::default()
                    };
                    (
                        quantities,
                        format!("{section:.0} cm³/m vinyl sheet piling"),
                        margin,
                        json!({"section_modulus_cm3_per_m": section}),
                        "vinyl",
                        "Vinyl sheet piles",
                    )
                }
                "soldier_pile" => {
                    // Each steel pile carries the earth load over its spacing.
                    let demand_per_pile = moment_per_m * SOLDIER_SPACING_M;
                    let need_cm3 = demand_per_pile / (STEEL_PHI * STEEL_FY_KPA) * 1.0e6 * (1.0 + extra);
                    let section = SHEET_SECTIONS_CM3
                        .iter()
                        .copied()
                        .find(|&z| z >= need_cm3)
                        .unwrap_or(SHEET_SECTIONS_CM3[SHEET_SECTIONS_CM3.len() - 1]);
                    let margin = STEEL_PHI * STEEL_FY_KPA * section / 1.0e6 / demand_per_pile;
                    let piles_per_m = 1.0 / SOLDIER_SPACING_M;
                    let quantities = Quantities {
                        sheet_steel_kg: piles_per_m * length * total * PILE_KG_PER_M_PER_CM3 * section,
                        timber_m3: length * height * LAGGING_M,
                        excavation_m3: length * 0.3 * total,
                        ..Quantities::default()
                    };
                    (
                        quantities,
                        format!("{section:.0} cm³ H-piles at {SOLDIER_SPACING_M:.1} m centres"),
                        margin,
                        json!({"pile_section_modulus_cm3": section, "pile_spacing_m": SOLDIER_SPACING_M}),
                        "steel",
                        "Soldier piles and lagging",
                    )
                }
                _ => {
                    // Steel sheet piles: the section modulus per metre of wall.
                    let need_cm3 = moment_per_m / (STEEL_PHI * STEEL_FY_KPA) * 1.0e6 * (1.0 + extra);
                    let section = SHEET_SECTIONS_CM3
                        .iter()
                        .copied()
                        .find(|&z| z >= need_cm3)
                        .unwrap_or(SHEET_SECTIONS_CM3[SHEET_SECTIONS_CM3.len() - 1]);
                    let margin = STEEL_PHI * STEEL_FY_KPA * section / 1.0e6 / moment_per_m;
                    let quantities = Quantities {
                        sheet_steel_kg: section * SHEET_KG_PER_M2_PER_CM3 * length * total,
                        excavation_m3: length * 0.3 * 0.5,
                        ..Quantities::default()
                    };
                    (
                        quantities,
                        format!("{section:.0} cm³/m steel sheet piling"),
                        margin,
                        json!({"section_modulus_cm3_per_m": section}),
                        "steel",
                        "Steel sheet piles",
                    )
                }
            };

            // Dredge level at y = 0; retained soil behind (x < 0) up to the top of the wall.
            let wall = rect(-0.1, -embed, 0.1, height);
            let section2d = vec![
                polygon(&rect(-3.0, 0.0, 0.0, height), "soil", "Retained soil"),
                polygon(&rect(0.0, -embed, 3.0, 0.0), "soil", "Ground"),
                polygon(&wall, mat, wall_label),
                line([-3.5, height], [3.5, height], "ground"),
                dimension([-3.8, 0.0], [-3.8, height], &format!("{} retained", metres(height)), 0.0),
                label([0.0, height + 0.3], section_text.as_str()),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, length, 0.3), mat, wall_label),
                dimension([0.0, -0.4], [length, -0.4], &format!("{} long", metres(length)), 0.0),
            ];
            let model3d = vec![
                prism(&rect(-3.0, 0.0, 0.0, height), length, "soil", "Retained soil", 0.25),
                prism(&rect(0.0, -embed, 3.0, 0.0), length, "soil", "Ground", 0.25),
                prism(&wall, length, mat, wall_label, 1.0),
            ];

            let check = ExtraCheck {
                code: "CANT-B1",
                name: "Bending capacity",
                standard: "Preliminary: timber 12 MPa; steel 0.9 × 275 MPa; vinyl 20 MPa (generic)",
                ok: margin >= 1.0,
                message: format!("Section capacity is {margin:.2} × the bending moment (1.00 minimum)"),
                value: round_to(margin, 2),
                limit: 1.0,
            };

            Built {
                name,
                variant,
                params: json!({
                    "height": height, "length": length, "material": material, "soil_type": soil_kind,
                    "surcharge_kpa": surcharge, "embedment_depth": round_to(embed, 2),
                    "section": section_json,
                }),
                compliance_params: json!({
                    "height": height,
                    "embedment_depth": embed,
                    "drainage_layer": true,
                    "surcharge_kpa": surcharge,
                    "overturning_ratio": round_to(passive_fs, 2),
                    "sliding_ratio": round_to(passive_fs, 2),
                    "engineer_reviewed": false,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Cantilever, passive resistance over the embedment divided by the factor of safety balances the active moment about the base. Bending at dredge level sizes the section. Anchored walls, groundwater and deflection are not modelled.",
                    "passive_factor_of_safety": passive_fs,
                    "embedment_m": round_to(total - height, 2),
                    "moment_knm_per_m": round_to(moment_per_m, 1),
                    "bending_margin": round_to(margin, 2),
                }),
                margin: Some(margin),
                extra_checks: vec![check],
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// MSE (geogrid reinforced soil)
// ---------------------------------------------------------------------------

/// A geogrid-reinforced soil wall with a concrete facing. Three options vary the layer spacing and
/// the reinforcement length. Checks: geogrid tension and pullout per layer, and overall overturning
/// and sliding of the reinforced mass. Generic values, for finetuning.
fn mse_alternatives(
    height: f64,
    length: f64,
    surcharge: f64,
    soil_kind: &str,
) -> Result<Vec<Built>, String> {
    let soil = soil(soil_kind)?;
    let (ka, _) = earth_pressure_coefficients(soil.phi_deg);
    let phi = soil.phi_deg.to_radians();
    let g = soil.unit_weight;
    let options: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 0.75, 0.7),
        ("Balanced", "balanced", 0.6, 0.8),
        ("Robust", "robust", 0.45, 0.9),
    ];
    Ok(options
        .into_iter()
        .map(|(name, variant, spacing, length_frac)| {
            let reinforced = (length_frac * height).max(2.5);
            let layers = ((height / spacing).floor() as usize).max(1);
            // Tension in the critical (base) layer, and its pullout resistance beyond the active zone.
            let sigma_base = g * height + surcharge;
            let tension = ka * sigma_base * spacing;
            let active_length = height * (std::f64::consts::FRAC_PI_4 - phi / 2.0).tan();
            let embedded = (reinforced - active_length).max(0.0);
            let pullout = 2.0 * MSE_PULLOUT_FACTOR * embedded * sigma_base * phi.tan();
            let margin_geogrid = (GEOGRID_T_ALLOW_KN_M / tension).min(pullout / tension);

            // Reinforced mass as a gravity block: overturning and sliding against the active thrust.
            let weight = g * height * reinforced;
            let thrust = 0.5 * ka * g * height * height + ka * surcharge * height;
            let overturning = (weight * reinforced / 2.0) / (thrust * height / 3.0);
            let sliding = weight * phi.tan() / thrust;
            let margin = margin_geogrid.min(overturning / 1.5).min(sliding / 1.5);

            let quantities = Quantities {
                geogrid_m2: layers as f64 * reinforced * length,
                aggregate_m3: reinforced * height * length,
                concrete_m3: FACING_THICKNESS_M * height * length,
                rebar_kg: FACING_THICKNESS_M * height * length * 90.0,
                excavation_m3: (reinforced + 0.5) * 0.3 * length,
                ..Quantities::default()
            };

            let face = rect(-FACING_THICKNESS_M, 0.0, 0.0, height);
            let mut section2d = vec![
                polygon(&rect(0.0, 0.0, reinforced, height), "aggregate", "Reinforced fill"),
                polygon(&face, "concrete", "Facing panels"),
                polygon(&rect(reinforced, 0.0, reinforced + 3.0, height), "soil", "Retained soil"),
                dimension([0.0, -0.4], [reinforced, -0.4], &format!("{} reinforcement", metres(reinforced)), 0.0),
                dimension([reinforced + 0.5, 0.0], [reinforced + 0.5, height], &format!("{} high", metres(height)), 0.0),
            ];
            for i in 0..layers {
                let z = (i as f64 + 0.5) * spacing;
                section2d.push(line([0.0, z], [reinforced, z], "hidden"));
            }
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, reinforced, length), "aggregate", "Reinforced fill"),
                polygon(&rect(-FACING_THICKNESS_M, 0.0, 0.0, length), "concrete", "Facing panels"),
            ];
            let model3d = vec![
                prism(&rect(0.0, 0.0, reinforced, height), length, "aggregate", "Reinforced fill", 0.9),
                prism(&face, length, "concrete", "Facing panels", 1.0),
            ];

            let check = ExtraCheck {
                code: "MSE-G1",
                name: "Geogrid tension and pullout",
                standard: "Preliminary: generic strength 40 kN/m, pullout factor 0.8",
                ok: margin_geogrid >= 1.0,
                message: format!("Geogrid capacity is {margin_geogrid:.2} × the base-layer demand (1.00 minimum)"),
                value: round_to(margin_geogrid, 2),
                limit: 1.0,
            };

            Built {
                name,
                variant,
                params: json!({
                    "height": height, "length": length, "material": "mse", "soil_type": soil_kind,
                    "surcharge_kpa": surcharge, "embedment_depth": round_to(0.3 * height, 2),
                    "layer_spacing_m": spacing, "reinforcement_m": round_to(reinforced, 2),
                }),
                compliance_params: json!({
                    "height": height,
                    "embedment_depth": 0.3 * height,
                    "drainage_layer": true,
                    "surcharge_kpa": surcharge,
                    "overturning_ratio": round_to(overturning, 2),
                    "sliding_ratio": round_to(sliding, 2),
                    "engineer_reviewed": false,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Simplified internal and external stability. Base-layer tension is Ka(γH+q)·Sv. Overturning and sliding are taken on the reinforced mass. Facing is not designed.",
                    "layers": layers,
                    "base_tension_kn_per_m": round_to(tension, 1),
                    "pullout_kn_per_m": round_to(pullout, 1),
                    "overturning_ratio": round_to(overturning, 2),
                    "sliding_ratio": round_to(sliding, 2),
                }),
                margin: Some(margin),
                extra_checks: vec![check],
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Soil nail wall (nailed cut face with shotcrete)
// ---------------------------------------------------------------------------

const NAIL_HOLE_DIAMETER_M: f64 = 0.1;
const NAIL_BAR_KG_M: f64 = 3.85; // 25 mm bar
const NAIL_BAR_CAPACITY_KN: f64 = 147.0; // 0.6 × 491 mm² × 500 MPa, generic
const NAIL_BOND_KPA: f64 = 100.0; // grout to soil bond, generic
const SHOTCRETE_THICKNESS_M: f64 = 0.1;

/// A soil nail wall on a cut face: grouted bars at a square grid, with shotcrete and mesh. Checks
/// nail demand against bar capacity and grout pullout. Generic values, for finetuning.
fn soil_nail_alternatives(
    height: f64,
    length: f64,
    surcharge: f64,
    soil_kind: &str,
) -> Result<Vec<Built>, String> {
    let soil = soil(soil_kind)?;
    let g = soil.unit_weight;
    let options: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 2.0, 0.6),
        ("Balanced", "balanced", 1.5, 0.8),
        ("Robust", "robust", 1.2, 1.0),
    ];
    Ok(options
        .into_iter()
        .map(|(name, variant, spacing, nail_frac)| {
            let nail_length = (nail_frac * height).max(3.0);
            let bond_length = 0.7 * nail_length;
            // Apparent pressure of 0.5γH over one nail's share of the face.
            let demand = 0.5 * (g * height + surcharge) * spacing * spacing;
            let pullout = std::f64::consts::PI * NAIL_HOLE_DIAMETER_M * bond_length * NAIL_BOND_KPA;
            let capacity = pullout.min(NAIL_BAR_CAPACITY_KN);
            let margin = capacity / demand;

            let nails = ((length / spacing).ceil() * (height / spacing).ceil()).max(1.0);
            let total_nail_m = nails * nail_length;
            let quantities = Quantities {
                concrete_m3: SHOTCRETE_THICKNESS_M * height * length
                    + total_nail_m * std::f64::consts::PI * (NAIL_HOLE_DIAMETER_M / 2.0).powi(2),
                sheet_steel_kg: total_nail_m * NAIL_BAR_KG_M + 10.0 * height * length,
                ..Quantities::default()
            };

            let cut_outline = vec![[0.0, 0.0], [3.0, 0.0], [3.0, height], [0.0, height]];
            let mut section2d = vec![
                polygon(&rect(0.0, 0.0, SHOTCRETE_THICKNESS_M, height), "concrete", "Shotcrete facing"),
                polygon(&rect(SHOTCRETE_THICKNESS_M, 0.0, 3.0, height), "soil", "Cut face soil"),
                line([0.0, 0.0], [3.5, 0.0], "ground"),
                dimension([-0.5, 0.0], [-0.5, height], &format!("{} cut", metres(height)), 0.0),
            ];
            let mut z = spacing / 2.0;
            while z < height {
                section2d.push(line([0.0, z], [nail_length.min(3.0), z], "hidden"));
                z += spacing;
            }
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, length, SHOTCRETE_THICKNESS_M), "concrete", "Shotcrete facing"),
                dimension([0.0, -0.4], [length, -0.4], &format!("{} long", metres(length)), 0.0),
            ];
            let model3d = vec![
                prism(&cut_outline, length, "soil", "Cut face soil", 0.25),
                prism(&rect(0.0, 0.0, SHOTCRETE_THICKNESS_M, height), length, "concrete", "Shotcrete facing", 1.0),
            ];

            let check = ExtraCheck {
                code: "NAIL-C1",
                name: "Nail capacity",
                standard: "Preliminary: 25 mm bar, 100 kPa grout bond, 0.5γH apparent pressure (generic)",
                ok: margin >= 1.0,
                message: format!("Nail capacity is {margin:.2} × its share of the earth load (1.00 minimum)"),
                value: round_to(margin, 2),
                limit: 1.0,
            };

            Built {
                name,
                variant,
                params: json!({
                    "height": height, "length": length, "material": "soil_nail", "soil_type": soil_kind,
                    "surcharge_kpa": surcharge, "embedment_depth": round_to(0.3 * height, 2),
                    "nail_spacing_m": spacing, "nail_length_m": round_to(nail_length, 2),
                }),
                compliance_params: json!({
                    "height": height,
                    "embedment_depth": 0.3 * height,
                    "drainage_layer": true,
                    "surcharge_kpa": surcharge,
                    "overturning_ratio": round_to(margin, 2),
                    "sliding_ratio": round_to(margin, 2),
                    "engineer_reviewed": false,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Nail demand is the apparent pressure over one nail's share of the face. Capacity is the lesser of bar strength and grout pullout beyond the active zone. Stability of the cut as a whole is not checked.",
                    "nail_demand_kn": round_to(demand, 1),
                    "nail_capacity_kn": round_to(capacity, 1),
                    "nails": nails,
                }),
                margin: Some(margin),
                extra_checks: vec![check],
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Counterfort wall (tall reinforced concrete)
// ---------------------------------------------------------------------------

const CF_PHI: f64 = 0.8; // flexural capacity factor
const CF_RHO: f64 = 0.005; // tension steel ratio, as for the bridge slab
const CF_FY: f64 = 500.0; // MPa
const CF_FC: f64 = 25.0; // MPa
const CF_COVER_M: f64 = 0.08;
const CF_COUNTERFORT_B: f64 = 0.3; // counterfort width, m
const CF_COUNTERFORT_D: f64 = 0.5; // counterfort depth, m
const CF_BASE_RATIO: f64 = 0.6; // base width as a share of the wall height

/// Flexural capacity (kN·m) of a rectangular section of width b (m) and effective depth d (m).
fn flexural_capacity(b: f64, d: f64) -> f64 {
    let rho_term = 1.0 - 0.6 * CF_RHO * CF_FY / CF_FC;
    CF_PHI * CF_RHO * CF_FY * d * d * rho_term * 1000.0 * b
}

/// A counterfort wall: a stem spanning between counterforts, with the base and counterforts in
/// concrete. Checks stem and counterfort bending and base overturning and sliding. Generic values.
fn counterfort_alternatives(
    height: f64,
    length: f64,
    surcharge: f64,
    soil_kind: &str,
    water: bool,
) -> Result<Vec<Built>, String> {
    let soil = soil(soil_kind)?;
    let (ka, _) = earth_pressure_coefficients(soil.phi_deg);
    let options: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 3.5, 8.0),
        ("Balanced", "balanced", 3.0, 7.0),
        ("Robust", "robust", 2.5, 6.0),
    ];
    let embed = (0.3 * height).max(0.5);
    let ht = height + embed;
    Ok(options
        .into_iter()
        .map(|(name, variant, spacing, thickness_div)| {
            let stem_t = (spacing / thickness_div).max(0.3);
            let base = round_up(CF_BASE_RATIO * ht, 0.25).max(1.0);
            // Stem: pressure at base spread over one span between counterforts, fixed both ends.
            let p_base = ka * (soil.unit_weight * ht + surcharge);
            let stem_demand = p_base * spacing * spacing / 12.0;
            let stem_cap = flexural_capacity(1.0, stem_t - CF_COVER_M);
            // Counterfort: the wall's earth load over its spacing, acting as a cantilever from the base.
            let cf_demand = ka * soil.unit_weight * ht.powi(3) / 6.0 * spacing;
            let cf_cap = flexural_capacity(CF_COUNTERFORT_B, CF_COUNTERFORT_D - CF_COVER_M);
            let margin_members = (stem_cap / stem_demand).min(cf_cap / cf_demand);

            // Base stability on the stem, base slab and counterfort weights.
            let stem_w = 24.0 * stem_t * ht;
            let base_w = 24.0 * base * 0.5;
            let cf_w = 24.0 * CF_COUNTERFORT_B * CF_COUNTERFORT_D * ht / spacing;
            let weights = [
                (stem_w, base - stem_t / 2.0),
                (base_w, base / 2.0),
                (cf_w, base * 0.6),
            ];
            let st = stability(ht, base, &weights, &soil, surcharge, water);
            let margin = margin_members.min(st.fs_overturning / 1.5).min(st.fs_sliding / 1.5);

            let quantities = Quantities {
                concrete_m3: (stem_t * ht + base * 0.5 + CF_COUNTERFORT_B * CF_COUNTERFORT_D * ht / spacing) * length,
                rebar_kg: 130.0 * (stem_t * ht + base * 0.5) * length,
                formwork_m2: 2.0 * ht * length,
                excavation_m3: (base + 0.6) * embed * length,
                ..Quantities::default()
            };

            let back = rect(base, 0.0, base + 2.0, ht);
            let wall_stem = vec![[0.0, -embed], [base, -embed], [base, 0.0], [stem_t, 0.0], [stem_t, ht], [0.0, ht]];
            let section2d = vec![
                polygon(&back, "soil", "Retained soil"),
                polygon(&wall_stem, "concrete", "Stem and base"),
                line([-1.0, 0.0], [base + 2.0, 0.0], "ground"),
                dimension([-0.5, 0.0], [-0.5, height], &format!("{} retained", metres(height)), 0.0),
                dimension([0.0, -0.4], [base, -0.4], &format!("{} base", metres(base)), 0.0),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, base, length), "concrete", "Base slab"),
                dimension([base + 0.4, 0.0], [base + 0.4, length], &format!("{} long", metres(length)), 0.0),
            ];
            let model3d = vec![
                prism(&wall_stem, length, "concrete", "Stem and base", 1.0),
                prism(&back, length, "soil", "Retained soil", 0.25),
            ];

            let check = ExtraCheck {
                code: "CF-M1",
                name: "Stem and counterfort bending",
                standard: "Preliminary: ρ 0.5%, fy 500 MPa, fc 25 MPa (generic)",
                ok: margin_members >= 1.0,
                message: format!("Member capacity is {margin_members:.2} × the bending demand (1.00 minimum)"),
                value: round_to(margin_members, 2),
                limit: 1.0,
            };

            Built {
                name,
                variant,
                params: json!({
                    "height": height, "length": length, "material": "counterfort", "soil_type": soil_kind,
                    "surcharge_kpa": surcharge, "embedment_depth": round_to(embed, 2),
                    "counterfort_spacing_m": spacing, "stem_thickness_m": round_to(stem_t, 2),
                    "base_width_m": base,
                }),
                compliance_params: json!({
                    "height": height,
                    "embedment_depth": embed,
                    "drainage_layer": true,
                    "surcharge_kpa": surcharge,
                    "overturning_ratio": round_to(st.fs_overturning, 2),
                    "sliding_ratio": round_to(st.fs_sliding, 2),
                    "engineer_reviewed": false,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Stem spans between counterforts (fixed ends). Counterfort bending from the earth load over its spacing. Base overturning and sliding by the gravity model. Reinforcement is not detailed.",
                    "stem_demand_knm_per_m": round_to(stem_demand, 1),
                    "stem_capacity_knm_per_m": round_to(stem_cap, 1),
                    "counterfort_demand_knm": round_to(cf_demand, 1),
                    "counterfort_capacity_knm": round_to(cf_cap, 1),
                }),
                margin: Some(margin),
                extra_checks: vec![check],
            }
        })
        .collect())
}

const ANCHOR_BOND_KPA: f64 = 150.0; // grout to soil bond for a tendon, generic
const ANCHOR_BAR_KN: f64 = 250.0; // a 32 mm bar at 0.6 × 500 MPa, generic
const ANCHOR_HOLE_DIAMETER_M: f64 = 0.15;
const ANCHOR_BAR_KG_M: f64 = 6.3; // 32 mm bar

/// A tied-back soldier pile and lagging wall: H-piles with one row of anchors at a third of the wall
/// height. Generic free-earth estimate. The anchor takes 60% of the active thrust. The pile bending
/// moment is taken as Pa·H/10. The embedment is half the cantilever embedment. The anchor is checked
/// against its bond length. Not a design: anchored walls need a proper stability and deflection check.
fn anchored_soldier_alternatives(
    height: f64,
    length: f64,
    surcharge: f64,
    soil_kind: &str,
) -> Result<Vec<Built>, String> {
    let soil = soil(soil_kind)?;
    let (ka, _) = earth_pressure_coefficients(soil.phi_deg);
    let g = soil.unit_weight;
    let thrust = 0.5 * ka * g * height * height + ka * surcharge * height;
    let anchor_share = 0.6;
    let anchor_depth = height / 3.0;
    let moment_per_m = thrust * height / 10.0;
    let spacing = SOLDIER_SPACING_M;
    let options: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 1.5, 0.0),
        ("Balanced", "balanced", 2.0, 0.15),
        ("Robust", "robust", 2.5, 0.3),
    ];
    Ok(options
        .into_iter()
        .map(|(name, variant, passive_fs, extra)| {
            let embed = round_up(0.5 * cantilever_embedment(height, &soil, surcharge, passive_fs), 0.05).max(0.5);
            let total = height + embed;

            // Pile section, from the moment carried by one pile over its spacing.
            let demand_per_pile = moment_per_m * spacing;
            let need_cm3 = demand_per_pile / (STEEL_PHI * STEEL_FY_KPA) * 1.0e6 * (1.0 + extra);
            let section = SHEET_SECTIONS_CM3
                .iter()
                .copied()
                .find(|&z| z >= need_cm3)
                .unwrap_or(SHEET_SECTIONS_CM3[SHEET_SECTIONS_CM3.len() - 1]);
            let pile_margin = STEEL_PHI * STEEL_FY_KPA * section / 1.0e6 / demand_per_pile;

            // Anchor: its load per pile against the bond length provided.
            let anchor_load_kn = anchor_share * thrust * spacing;
            let bond_length = (0.5 * height).max(3.0);
            let pullout = std::f64::consts::PI * ANCHOR_HOLE_DIAMETER_M * bond_length * ANCHOR_BOND_KPA;
            let anchor_capacity = pullout.min(ANCHOR_BAR_KN);
            let anchor_margin = anchor_capacity / anchor_load_kn;

            let margin = pile_margin.min(anchor_margin);
            let anchors_per_m = 1.0 / spacing;
            let anchor_length = bond_length + 0.4 * height;
            let quantities = Quantities {
                sheet_steel_kg: (1.0 / spacing) * length * total * PILE_KG_PER_M_PER_CM3 * section
                    + anchors_per_m * length * anchor_length * ANCHOR_BAR_KG_M,
                timber_m3: length * height * LAGGING_M,
                concrete_m3: anchors_per_m
                    * length
                    * anchor_length
                    * std::f64::consts::PI
                    * (ANCHOR_HOLE_DIAMETER_M / 2.0).powi(2),
                excavation_m3: length * total * 0.3,
                ..Quantities::default()
            };

            let wall = rect(-0.1, -embed, 0.1, height);
            let section2d = vec![
                polygon(&rect(-3.0, 0.0, 0.0, height), "soil", "Retained soil"),
                polygon(&rect(0.0, -embed, 3.0, 0.0), "soil", "Ground"),
                polygon(&wall, "steel", "Soldier piles and lagging"),
                line([-3.5, anchor_depth], [-0.1, anchor_depth], "ground"),
                dimension([-3.8, 0.0], [-3.8, height], &format!("{} retained", metres(height)), 0.0),
                label([0.0, height + 0.3], &format!("{section:.0} cm³ piles, anchor at {} below top", metres(anchor_depth))),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, length, 0.3), "steel", "Soldier piles and lagging"),
                dimension([0.0, -0.4], [length, -0.4], &format!("{} long", metres(length)), 0.0),
            ];
            let model3d = vec![
                prism(&rect(-3.0, 0.0, 0.0, height), length, "soil", "Retained soil", 0.25),
                prism(&rect(0.0, -embed, 3.0, 0.0), length, "soil", "Ground", 0.25),
                prism(&wall, length, "steel", "Soldier piles and lagging", 1.0),
            ];

            let checks = vec![
                ExtraCheck {
                    code: "ANC-P1",
                    name: "Pile bending",
                    standard: "Generic free-earth estimate: Pa·H/10, 0.9 × 275 MPa",
                    ok: pile_margin >= 1.0,
                    message: format!("Pile capacity is {pile_margin:.2} × the bending moment (1.00 minimum)"),
                    value: round_to(pile_margin, 2),
                    limit: 1.0,
                },
                ExtraCheck {
                    code: "ANC-A1",
                    name: "Anchor capacity",
                    standard: "Generic: 150 kPa tendon bond, 250 kN bar",
                    ok: anchor_margin >= 1.0,
                    message: format!("Anchor capacity is {anchor_margin:.2} × its load (1.00 minimum)"),
                    value: round_to(anchor_margin, 2),
                    limit: 1.0,
                },
            ];

            Built {
                name,
                variant,
                params: json!({
                    "height": height, "length": length, "material": "soldier_anchored",
                    "soil_type": soil_kind, "surcharge_kpa": surcharge,
                    "embedment_depth": round_to(embed, 2), "anchor_depth_m": round_to(anchor_depth, 2),
                    "pile_section_modulus_cm3": section,
                }),
                compliance_params: json!({
                    "height": height,
                    "embedment_depth": embed,
                    "drainage_layer": true,
                    "surcharge_kpa": surcharge,
                    "overturning_ratio": round_to(passive_fs, 2),
                    "sliding_ratio": round_to(passive_fs, 2),
                    "engineer_reviewed": false,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Generic free-earth estimate for a tied-back wall. The anchor takes 60% of the active thrust at H/3. The pile moment is Pa·H/10. Anchors are checked against their bond length only. Not a design.",
                    "active_thrust_kn_per_m": round_to(thrust, 1),
                    "anchor_load_kn": round_to(anchor_load_kn, 1),
                    "anchor_capacity_kn": round_to(anchor_capacity, 1),
                    "bending_margin": round_to(pile_margin, 2),
                }),
                margin: Some(margin),
                extra_checks: checks,
            }
        })
        .collect())
}

fn wall_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let height = number(p, "height", 3.0, 0.5, 12.0, "Wall height")?;
    let length = number(p, "length", 20.0, 1.0, 200.0, "Wall length")?;
    let surcharge = number(p, "surcharge_kpa", 5.0, 0.0, 50.0, "Surcharge")?;
    let material = text(p, "material", "concrete");
    let soil_kind = text(p, "soil_type", "granular");
    let water = flag(p, "water_table", false);
    let gravity_unit = match material {
        "gabion" => Some(GABION_UNIT),
        "block" => Some(BLOCK_UNIT),
        "stone" => Some(STONE_UNIT),
        "crib" => Some(CRIB_UNIT),
        "timber" | "sheet_pile" | "vinyl" | "soldier_pile" => {
            return cantilever_alternatives(material, height, length, surcharge, soil_kind);
        }
        "soldier_anchored" => {
            return anchored_soldier_alternatives(height, length, surcharge, soil_kind);
        }
        "mse" => return mse_alternatives(height, length, surcharge, soil_kind),
        "soil_nail" => return soil_nail_alternatives(height, length, surcharge, soil_kind),
        "counterfort" => {
            return counterfort_alternatives(height, length, surcharge, soil_kind, water);
        }
        "concrete" => None,
        _ => {
            return Err(format!(
                "Generation covers concrete, gabion, segmental block, stone, crib, timber, sheet pile, vinyl, soldier pile, MSE, soil nail and counterfort walls. A {material} wall needs an engineer's design."
            ));
        }
    };
    let gravity = gravity_unit.is_some();
    let soil = soil(soil_kind)?;

    // (name, variant, embedment as a fraction of height, base width as a fraction of total height)
    let variants: [(&str, &str, f64, f64); 3] = [
        (
            "Economy",
            "economy",
            0.30,
            if gravity { 0.50 } else { 0.55 },
        ),
        (
            "Balanced",
            "balanced",
            0.35,
            if gravity { 0.60 } else { 0.65 },
        ),
        ("Robust", "robust", 0.40, if gravity { 0.75 } else { 0.80 }),
    ];

    variants
        .into_iter()
        .map(|(name, variant, embed_frac, width_frac)| {
            let embed = round_up(embed_frac * height, 0.05).max(0.5);
            let ht = embed + height;
            if let Some(unit) = gravity_unit {
                gabion_wall(
                    unit, name, variant, height, length, embed, ht, width_frac, &soil, soil_kind,
                    surcharge, water,
                )
            } else {
                concrete_wall(
                    name, variant, height, length, embed, ht, width_frac, &soil, soil_kind,
                    surcharge, water,
                )
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn concrete_wall(
    name: &'static str,
    variant: &'static str,
    height: f64,
    length: f64,
    embed: f64,
    ht: f64,
    width_frac: f64,
    soil: &Soil,
    soil_kind: &str,
    surcharge: f64,
    water: bool,
) -> Result<Built, String> {
    let tb = round_up(ht / 10.0, 0.05).max(0.3); // base slab thickness
    let t = round_up(ht / 12.0, 0.05).max(0.25); // stem thickness
    let toe = round_up(0.28 * round_up(width_frac * ht, 0.05), 0.05).max(0.3);
    let b = round_up(width_frac * ht, 0.05).max(toe + t + 0.3);
    let heel = b - toe - t;

    let profile: Vec<Pt> = vec![
        [0.0, 0.0],
        [b, 0.0],
        [b, tb],
        [toe + t, tb],
        [toe + t, ht],
        [toe, ht],
        [toe, tb],
        [0.0, tb],
    ];
    let back_soil = rect(toe + t, 0.0, b + 1.5, ht);
    let front_soil = rect(-1.5, 0.0, toe, embed);

    let w_stem = t * (ht - tb) * CONCRETE_UNIT_WEIGHT;
    let w_base = b * tb * CONCRETE_UNIT_WEIGHT;
    let w_soil = heel * (ht - tb) * soil.unit_weight;
    let weights = [
        (w_stem, toe + t / 2.0),
        (w_base, b / 2.0),
        (w_soil, toe + t + heel / 2.0),
    ];
    let st = stability(ht, b, &weights, soil, surcharge, water);

    let concrete_m3 = area(&profile) * length;
    let quantities = Quantities {
        concrete_m3,
        rebar_kg: concrete_m3 * 90.0, // typical cantilever wall, about 90 kg/m³
        formwork_m2: (2.0 * (ht - tb) + b + toe) * length,
        excavation_m3: (b + 0.6) * embed * length,
        aggregate_m3: 0.3 * (ht - tb) * length,
        gabion_m3: 0.0,
        ..Quantities::default()
    };

    let section2d = vec![
        polygon(&back_soil, "soil", "Retained soil"),
        polygon(&front_soil, "soil", "Ground"),
        polygon(&profile, "concrete", "Concrete wall"),
        polygon(
            &rect(toe + t, tb, toe + t + 0.3, ht),
            "aggregate",
            "Drainage layer",
        ),
        line([-1.5, embed], [toe, embed], "ground"),
        dimension(
            [b + 0.4, 0.0],
            [b + 0.4, ht],
            &format!("{} total", metres(ht)),
            0.3,
        ),
        dimension(
            [-1.0, embed],
            [-1.0, ht],
            &format!("{} retained", metres(height)),
            0.0,
        ),
        dimension([0.0, -0.3], [b, -0.3], &format!("{} base", metres(b)), 0.0),
        label(
            [toe + t / 2.0, ht + 0.25],
            &format!("Stem {} thick", metres(t)),
        ),
    ];

    let plan2d = vec![
        polygon(&rect(0.0, 0.0, b, length), "concrete", "Base slab"),
        polygon(&rect(toe, 0.0, toe + t, length), "concrete", "Stem"),
        dimension([0.0, -0.4], [b, -0.4], &metres(b), 0.0),
        dimension([b + 0.4, 0.0], [b + 0.4, length], &metres(length), 0.0),
    ];

    let model3d = vec![
        prism(&front_soil, length, "soil", "Ground", 0.25),
        prism(&back_soil, length, "soil", "Retained soil", 0.25),
        prism(&profile, length, "concrete", "Concrete wall", 1.0),
    ];

    let ratio = (st.fs_overturning / 1.5)
        .min(st.fs_sliding / 1.5)
        .min(soil.bearing_kpa / st.bearing_max_kpa);

    let params = json!({
        "height": height, "length": length, "material": "concrete", "soil_type": soil_kind,
        "water_table": water, "surcharge_kpa": surcharge,
        "embedment_depth": round_to(embed, 2), "base_width": round_to(b, 2),
        "base_thickness": round_to(tb, 2), "stem_thickness": round_to(t, 2),
        "toe_length": round_to(toe, 2), "heel_length": round_to(heel, 2),
    });
    Ok(Built {
        name,
        variant,
        compliance_params: json!({
            "height": height, "embedment_depth": embed, "drainage_layer": true,
            "surcharge_kpa": surcharge,
            "overturning_ratio": round_to(st.fs_overturning, 2),
            "sliding_ratio": round_to(st.fs_sliding, 2),
            "engineer_reviewed": false,
        }),
        params,
        section2d,
        plan2d,
        model3d,
        quantities,
        analysis: wall_analysis(&st, soil),
        margin: Some(ratio),
        extra_checks: vec![bearing_check(st.bearing_max_kpa, soil.bearing_kpa)],
    })
}

/// What a gravity wall is built from. Gabion baskets and segmental blocks share one stability model.
#[derive(Clone, Copy)]
struct GravityUnit {
    key: &'static str,
    material: &'static str,
    label: &'static str,
    unit_weight: f64,
    /// How the wall's volume is priced: gabion fill, concrete, or granular fill (see the assumptions).
    fill: WallFill,
}

#[derive(Clone, Copy, PartialEq)]
enum WallFill {
    Gabion,
    Concrete,
    Granular,
}

const GABION_UNIT: GravityUnit = GravityUnit {
    key: "gabion",
    material: "gabion",
    label: "Gabion wall",
    unit_weight: GABION_UNIT_WEIGHT,
    fill: WallFill::Gabion,
};

const BLOCK_UNIT_WEIGHT: f64 = 21.0; // kN/m³, solid concrete block with its voids filled
const STONE_UNIT_WEIGHT: f64 = 22.0; // kN/m³, dense hard stone

const BLOCK_UNIT: GravityUnit = GravityUnit {
    key: "block",
    material: "concrete",
    label: "Segmental block wall",
    unit_weight: BLOCK_UNIT_WEIGHT,
    fill: WallFill::Concrete,
};

const STONE_UNIT: GravityUnit = GravityUnit {
    key: "stone",
    material: "concrete",
    label: "Stone-faced gravity wall",
    unit_weight: STONE_UNIT_WEIGHT,
    fill: WallFill::Concrete,
};

const CRIB_UNIT_WEIGHT: f64 = 19.0; // kN/m³, stone-filled cribs

const CRIB_UNIT: GravityUnit = GravityUnit {
    key: "crib",
    material: "aggregate",
    label: "Crib wall",
    unit_weight: CRIB_UNIT_WEIGHT,
    fill: WallFill::Granular,
};

#[allow(clippy::too_many_arguments)]
fn gabion_wall(
    unit: GravityUnit,
    name: &'static str,
    variant: &'static str,
    height: f64,
    length: f64,
    embed: f64,
    ht: f64,
    width_frac: f64,
    soil: &Soil,
    soil_kind: &str,
    surcharge: f64,
    water: bool,
) -> Result<Built, String> {
    let b = round_up(width_frac * ht, 0.25).max(1.0);
    let courses = ht.ceil() as usize;
    let width_at = |i: usize| (b - 0.25 * i as f64).max(1.0);

    // Front face vertical, back face stepped in by 250 mm per 1 m course.
    let mut profile: Vec<Pt> = vec![[0.0, 0.0]];
    let mut weights = Vec::new();
    let mut volume_per_m = 0.0;
    for i in 0..courses {
        let y0 = i as f64;
        let y1 = ((i + 1) as f64).min(ht);
        let w = width_at(i);
        profile.push([w, y0]);
        profile.push([w, y1]);
        weights.push((w * (y1 - y0) * unit.unit_weight, w / 2.0));
        volume_per_m += w * (y1 - y0);
    }
    profile.push([0.0, ht]);

    let back_soil = rect(width_at(0), 0.0, b + 1.5, ht);
    let front_soil = rect(-1.5, 0.0, 0.0, embed);
    let st = stability(ht, b, &weights, soil, surcharge, water);

    let mut quantities = Quantities {
        excavation_m3: (b + 0.6) * embed * length,
        ..Quantities::default()
    };
    match unit.fill {
        WallFill::Gabion => quantities.gabion_m3 = volume_per_m * length,
        WallFill::Concrete => quantities.concrete_m3 = volume_per_m * length,
        WallFill::Granular => quantities.aggregate_m3 = volume_per_m * length,
    }
    // Crib members: generic 150 mm of timber over the face, priced as timber.
    if unit.key == "crib" {
        quantities.timber_m3 = 0.15 * ht * length;
    }

    let mut section2d = vec![
        polygon(&back_soil, "soil", "Retained soil"),
        polygon(&front_soil, "soil", "Ground"),
        polygon(&profile, unit.material, unit.label),
        line([-1.5, embed], [0.0, embed], "ground"),
        dimension(
            [b + 0.4, 0.0],
            [b + 0.4, ht],
            &format!("{} total", metres(ht)),
            0.3,
        ),
        dimension(
            [-1.0, embed],
            [-1.0, ht],
            &format!("{} retained", metres(height)),
            0.0,
        ),
        dimension([0.0, -0.3], [b, -0.3], &format!("{} base", metres(b)), 0.0),
    ];
    for i in 1..courses {
        section2d.push(line([0.0, i as f64], [width_at(i), i as f64], "hidden"));
    }

    let plan2d = vec![
        polygon(&rect(0.0, 0.0, b, length), unit.material, unit.label),
        dimension([0.0, -0.4], [b, -0.4], &metres(b), 0.0),
        dimension([b + 0.4, 0.0], [b + 0.4, length], &metres(length), 0.0),
    ];
    let model3d = vec![
        prism(&front_soil, length, "soil", "Ground", 0.25),
        prism(&back_soil, length, "soil", "Retained soil", 0.25),
        prism(&profile, length, unit.material, unit.label, 1.0),
    ];

    let ratio = (st.fs_overturning / 1.5)
        .min(st.fs_sliding / 1.5)
        .min(soil.bearing_kpa / st.bearing_max_kpa);

    Ok(Built {
        name,
        variant,
        params: json!({
            "height": height, "length": length, "material": unit.key, "soil_type": soil_kind,
            "water_table": water, "surcharge_kpa": surcharge,
            "embedment_depth": round_to(embed, 2), "base_width": round_to(b, 2),
        }),
        compliance_params: json!({
            "height": height, "embedment_depth": embed,
            // The stone fill drains freely, so a separate drainage layer is not needed.
            "drainage_layer": true,
            "surcharge_kpa": surcharge,
            "overturning_ratio": round_to(st.fs_overturning, 2),
            "sliding_ratio": round_to(st.fs_sliding, 2),
            "engineer_reviewed": false,
        }),
        section2d,
        plan2d,
        model3d,
        quantities,
        analysis: wall_analysis(&st, soil),
        margin: Some(ratio),
        extra_checks: vec![bearing_check(st.bearing_max_kpa, soil.bearing_kpa)],
    })
}

fn wall_analysis(st: &Stability, soil: &Soil) -> Value {
    json!({
        "method": "Rankine active pressure; passive resistance ignored",
        "overturning_factor": round_to(st.fs_overturning, 2),
        "sliding_factor": round_to(st.fs_sliding, 2),
        "max_bearing_kpa": round_to(st.bearing_max_kpa, 1),
        "allowable_bearing_kpa": soil.bearing_kpa,
        "base_eccentricity_m": round_to(st.eccentricity, 2),
        "active_force_kn_per_m": round_to(st.active_force_kn, 1),
        "friction_angle_deg": soil.phi_deg,
        "soil_unit_weight_kn_m3": soil.unit_weight,
    })
}

fn bearing_check(actual: f64, allowable: f64) -> ExtraCheck {
    let ok = actual <= allowable;
    ExtraCheck {
        code: "GEN-B1",
        name: "Founding pressure",
        standard: "Preliminary analysis",
        ok,
        message: format!(
            "Maximum base pressure {actual:.0} kPa {} allowable {allowable:.0} kPa",
            if ok { "≤" } else { ">" }
        ),
        value: round_to(actual, 1),
        limit: allowable,
    }
}

// ---------------------------------------------------------------------------
// Strip foundation
// ---------------------------------------------------------------------------

fn foundation_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let load = number(p, "load_kn_per_m", 150.0, 10.0, 2000.0, "Applied load")?;
    let bearing = number(
        p,
        "bearing_capacity_kpa",
        150.0,
        25.0,
        1000.0,
        "Allowable bearing",
    )?;
    let wall_t = number(p, "wall_thickness", 0.2, 0.1, 1.0, "Wall thickness")?;
    let depth = number(p, "depth", 0.8, 0.3, 5.0, "Foundation depth")?;
    let length = number(p, "length", 20.0, 1.0, 500.0, "Footing length")?;

    let w_min = round_up((load / bearing).max(3.0 * wall_t).max(0.3), 0.05);
    let variants: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 1.0, depth),
        ("Balanced", "balanced", 1.2, depth),
        ("Robust", "robust", 1.5, depth.max(0.6)),
    ];

    Ok(variants
        .into_iter()
        .map(|(name, variant, factor, d)| {
            let w = round_up(w_min * factor, 0.05);
            let projection = (w - wall_t) / 2.0;
            let th = round_up(projection * 0.75, 0.05).max(0.2).min(d);
            let top = d + 0.3; // wall stub rises 300 mm above ground
            let x0 = (w - wall_t) / 2.0;

            let profile: Vec<Pt> = vec![
                [0.0, 0.0], [w, 0.0], [w, th], [x0 + wall_t, th], [x0 + wall_t, top], [x0, top], [x0, th], [0.0, th],
            ];
            let concrete_m3 = area(&profile) * length;
            let quantities = Quantities {
                concrete_m3,
                rebar_kg: concrete_m3 * 60.0,
                formwork_m2: (2.0 * th + 2.0 * (top - th)) * length,
                excavation_m3: (w + 0.4) * d * length,
                ..Quantities::default()
            };

            let actual = load / w;
            let section2d = vec![
                polygon(&rect(-1.0, 0.0, w + 1.0, d), "soil", "Ground"),
                polygon(&profile, "concrete", "Strip footing"),
                line([-1.0, d], [w + 1.0, d], "ground"),
                dimension([0.0, -0.3], [w, -0.3], &format!("{} wide", metres(w)), 0.0),
                dimension([w + 0.4, 0.0], [w + 0.4, th], &format!("{} thick", metres(th)), 0.0),
                dimension([-0.5, 0.0], [-0.5, d], &format!("{} deep", metres(d)), 0.0),
                label([w / 2.0, top + 0.2], &format!("Load {load:.0} kN/m")),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, w, length), "concrete", "Footing"),
                polygon(&rect(x0, 0.0, x0 + wall_t, length), "concrete", "Wall above"),
                dimension([0.0, -0.4], [w, -0.4], &metres(w), 0.0),
                dimension([w + 0.4, 0.0], [w + 0.4, length], &metres(length), 0.0),
            ];
            let model3d = vec![
                prism(&rect(-1.0, 0.0, w + 1.0, d), length, "soil", "Ground", 0.25),
                prism(&profile, length, "concrete", "Strip footing", 1.0),
            ];

            Built {
                name,
                variant,
                params: json!({
                    "load_kn_per_m": load, "bearing_capacity_kpa": bearing, "wall_thickness": wall_t,
                    "depth": d, "length": length, "width": round_to(w, 2), "footing_thickness": round_to(th, 2),
                }),
                compliance_params: json!({
                    "width": w, "depth": d, "wall_thickness": wall_t,
                    "bearing_capacity_kpa": bearing, "load_kn_per_m": load,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Uniform bearing pressure under the footing",
                    "actual_bearing_kpa": round_to(actual, 1),
                    "allowable_bearing_kpa": bearing,
                    "minimum_width_m": round_to(load / bearing, 2),
                }),
                margin: Some(bearing / actual),
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Box culvert
// ---------------------------------------------------------------------------

fn culvert_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let span = number(p, "span", 2.4, 0.6, 6.0, "Clear span")?;
    let height = number(p, "height", 1.8, 0.6, 4.0, "Internal height")?;
    let cover = number(p, "cover", 1.0, 0.0, 10.0, "Fill cover")?;
    let length = number(p, "length", 10.0, 1.0, 100.0, "Barrel length")?;

    let variants: [(&str, &str, f64); 3] = [
        ("Economy", "economy", 0.9),
        ("Balanced", "balanced", 1.0),
        ("Robust", "robust", 1.25),
    ];

    Ok(variants
        .into_iter()
        .map(|(name, variant, factor)| {
            // Rule-of-thumb member thickness from span and cover. Not a structural design.
            let t = round_up(factor * (span / 10.0 + 0.04 * cover), 0.025).max(0.2);
            let w = span + 2.0 * t;
            let h = height + 2.0 * t;

            let outer = rect(0.0, 0.0, w, h);
            let inner = rect(t, t, t + span, t + height);
            let concrete_m3 = (area(&outer) - area(&inner)) * length;
            let quantities = Quantities {
                concrete_m3,
                rebar_kg: concrete_m3 * 110.0,
                formwork_m2: (2.0 * (w + h) + 2.0 * (span + height)) * length,
                excavation_m3: (w + 1.2) * (h + 0.15) * length,
                aggregate_m3: (w + 0.6) * 0.15 * length,
                ..Quantities::default()
            };

            let section2d = vec![
                polygon(&rect(-1.5, -0.15, w + 1.5, h + cover), "soil", "Fill"),
                polygon(&rect(-0.3, -0.15, w + 0.3, 0.0), "aggregate", "Bedding"),
                polygon(&outer, "concrete", "Box culvert"),
                polygon(&inner, "void", "Opening"),
                line([-1.5, h + cover], [w + 1.5, h + cover], "ground"),
                dimension(
                    [t, t + height / 2.0],
                    [t + span, t + height / 2.0],
                    &format!("{} span", metres(span)),
                    0.0,
                ),
                dimension(
                    [w + 0.4, 0.0],
                    [w + 0.4, h],
                    &format!("{} overall", metres(h)),
                    0.0,
                ),
                dimension(
                    [w + 1.0, h],
                    [w + 1.0, h + cover],
                    &format!("{} cover", metres(cover)),
                    0.0,
                ),
                label(
                    [w / 2.0, t + height / 2.0 - 0.25],
                    &format!("Walls and slabs {} thick", metres(t)),
                ),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, w, length), "concrete", "Barrel"),
                polygon(&rect(t, 0.0, t + span, length), "void", "Opening"),
                dimension([0.0, -0.4], [w, -0.4], &metres(w), 0.0),
                dimension([w + 0.4, 0.0], [w + 0.4, length], &metres(length), 0.0),
                label([w / 2.0, length / 2.0], "Flow"),
            ];
            let model3d = vec![
                prism(&rect(-1.5, 0.0, 0.0, h), length, "soil", "Embankment", 0.25),
                prism(
                    &rect(w, 0.0, w + 1.5, h),
                    length,
                    "soil",
                    "Embankment",
                    0.25,
                ),
                prism(
                    &rect(-1.5, h, w + 1.5, h + cover),
                    length,
                    "soil",
                    "Fill cover",
                    0.25,
                ),
                prism_with_hole(&outer, &inner, length, "concrete", "Box culvert"),
            ];

            Built {
                name,
                variant,
                params: json!({
                    "span": span, "height": height, "cover": cover, "length": length,
                    "member_thickness": round_to(t, 3),
                }),
                compliance_params: json!({"span": span, "height": height, "cover": cover}),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Rule-of-thumb member sizing. No structural analysis",
                    "member_thickness_m": round_to(t, 3),
                }),
                margin: None,
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Road cross-section
// ---------------------------------------------------------------------------

const ASPHALT_RATE_T: f64 = 230.0; // $/t laid, hot-mix asphalt (indicative)
const ASPHALT_DENSITY: f64 = 2400.0; // kg/m³ compacted
const ASPHALT_CARBON: f64 = 0.07; // kg CO2e per kg (indicative)
const KERB_WIDTH: f64 = 0.15;
const KERB_HEIGHT: f64 = 0.2;
const FOOTPATH_THICKNESS: f64 = 0.1;
const GRASS_RATE: f64 = 12.0; // $/m², topsoil and grass (indicative)

/// Indicative pavement layers (subbase, basecourse) in metres for a subgrade CBR in per cent.
/// This is not a pavement design: traffic loading is not considered.
fn pavement_layers(cbr: f64) -> (f64, f64) {
    let subbase = if cbr >= 10.0 {
        0.0
    } else if cbr >= 5.0 {
        0.15
    } else if cbr >= 3.0 {
        0.25
    } else {
        0.35
    };
    let basecourse = if cbr >= 10.0 { 0.15 } else { 0.2 };
    (subbase, basecourse)
}

fn road_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let carriageway = number(p, "carriageway_width", 7.0, 4.0, 20.0, "Carriageway width")?;
    let lanes = number(p, "lanes", 2.0, 1.0, 4.0, "Number of lanes")?.round();
    let footpath = number(p, "footpath_width", 1.5, 0.0, 4.0, "Footpath width")?;
    let footpath_both = flag(p, "footpath_both", false);
    let kerb = flag(p, "kerb", true);
    let cbr = number(p, "subgrade_cbr", 5.0, 1.0, 30.0, "Subgrade CBR")?;
    let length = number(p, "length", 100.0, 5.0, 2000.0, "Road length")?;

    let (subbase0, basecourse0) = pavement_layers(cbr);
    // (name, variant, surfacing, extra basecourse, extra subbase)
    let variants: [(&str, &str, f64, f64, f64); 3] = [
        ("Economy", "economy", 0.04, 0.0, 0.0),
        ("Balanced", "balanced", 0.04, 0.05, 0.05),
        ("Robust", "robust", 0.05, 0.05, 0.1),
    ];

    let h = carriageway / 2.0;
    let kw = if kerb { KERB_WIDTH } else { 0.0 };
    let hb = h + kw; // half width of the basecourse, to the back of the kerb
    let right_fp = if footpath > 0.0 { footpath } else { 0.0 };
    let left_fp = if footpath_both { right_fp } else { 0.0 };
    let outer_l = -(hb + left_fp);
    let outer_r = hb + right_fp;
    let lane_width = carriageway / lanes;
    let footpath_sides = f64::from(u8::from(right_fp > 0.0) + u8::from(left_fp > 0.0));
    let kerb_sides = if kerb { 2.0 } else { 0.0 };

    Ok(variants
        .into_iter()
        .map(|(name, variant, surf, add_base, add_sub)| {
            let sub_t = subbase0 + add_sub;
            let base_t = basecourse0 + add_base;
            let y0 = sub_t + base_t; // top of the basecourse, which is the kerb level
            let total_t = y0 + surf; // top of the surfacing at the crown

            let mut section2d = vec![polygon(
                &rect(outer_l - 1.0, -1.0, outer_r + 1.0, y0),
                "soil",
                "Subgrade and verge",
            )];
            if sub_t > 0.0 {
                section2d.push(polygon(&rect(-hb, 0.0, hb, sub_t), "aggregate", "Subbase"));
                section2d.push(label([0.0, sub_t / 2.0], &format!("Subbase {} mm", (sub_t * 1000.0).round() as i64)));
            }
            section2d.push(polygon(&rect(-hb, sub_t, hb, y0), "aggregate", "Basecourse"));
            section2d.push(polygon(&rect(-h, y0, h, total_t), "asphalt", "Asphalt surfacing"));
            if kerb {
                section2d.push(polygon(&rect(-h - KERB_WIDTH, y0, -h, y0 + KERB_HEIGHT), "concrete", "Kerb"));
                section2d.push(polygon(&rect(h, y0, h + KERB_WIDTH, y0 + KERB_HEIGHT), "concrete", "Kerb"));
            }
            if right_fp > 0.0 {
                section2d.push(polygon(
                    &rect(hb, y0 - FOOTPATH_THICKNESS, hb + right_fp, y0),
                    "concrete",
                    "Footpath",
                ));
            }
            if left_fp > 0.0 {
                section2d.push(polygon(
                    &rect(-hb - left_fp, y0 - FOOTPATH_THICKNESS, -hb, y0),
                    "concrete",
                    "Footpath",
                ));
            }
            section2d.extend([
                line([outer_l - 1.0, y0], [outer_r + 1.0, y0], "ground"),
                dimension(
                    [-h, y0 + 0.6],
                    [h, y0 + 0.6],
                    &format!("{} carriageway, {} lanes", metres(carriageway), lanes as i64),
                    0.0,
                ),
                dimension(
                    [outer_l - 0.6, 0.0],
                    [outer_l - 0.6, total_t],
                    &format!("{} pavement", metres(total_t)),
                    0.0,
                ),
                label([0.0, y0 + surf / 2.0], &format!("Asphalt {} mm", (surf * 1000.0).round() as i64)),
                label([0.0, y0 - base_t / 2.0], &format!("Basecourse {} mm", (base_t * 1000.0).round() as i64)),
            ]);

            let mut plan2d = vec![polygon(&rect(-h, 0.0, h, length), "asphalt", "Carriageway")];
            for i in 1..lanes as usize {
                let x = -h + lane_width * i as f64;
                plan2d.push(line([x, 0.0], [x, length], "hidden"));
            }
            if kerb {
                plan2d.push(polygon(&rect(-h - KERB_WIDTH, 0.0, -h, length), "concrete", "Kerb"));
                plan2d.push(polygon(&rect(h, 0.0, h + KERB_WIDTH, length), "concrete", "Kerb"));
            }
            if right_fp > 0.0 {
                plan2d.push(polygon(&rect(hb, 0.0, hb + right_fp, length), "concrete", "Footpath"));
            }
            if left_fp > 0.0 {
                plan2d.push(polygon(&rect(-hb - left_fp, 0.0, -hb, length), "concrete", "Footpath"));
            }
            plan2d.push(dimension(
                [outer_l, -1.5],
                [outer_r, -1.5],
                &metres(outer_r - outer_l),
                0.0,
            ));
            plan2d.push(dimension(
                [outer_r + 1.0, 0.0],
                [outer_r + 1.0, length],
                &metres(length),
                0.0,
            ));

            let quantities = Quantities {
                concrete_m3: kerb_sides * KERB_WIDTH * KERB_HEIGHT * length
                    + (left_fp + right_fp) * FOOTPATH_THICKNESS * length,
                formwork_m2: kerb_sides * KERB_HEIGHT * length
                    + footpath_sides * FOOTPATH_THICKNESS * length,
                excavation_m3: (outer_r - outer_l + 0.6) * total_t * length,
                pavement_m3: 2.0 * hb * (sub_t + base_t) * length,
                asphalt_m3: carriageway * surf * length,
                ..Quantities::default()
            };

            Built {
                name,
                variant,
                params: json!({
                    "carriageway_width": carriageway, "lanes": lanes as i64,
                    "footpath_width": footpath, "footpath_both": footpath_both, "kerb": kerb,
                    "subgrade_cbr": cbr, "length": length,
                    "subbase_m": round_to(sub_t, 3), "basecourse_m": round_to(base_t, 3),
                    "surfacing_m": round_to(surf, 3),
                }),
                compliance_params: json!({
                    "carriageway_width": carriageway, "lanes": lanes,
                    "footpath_width": footpath, "subgrade_cbr": cbr,
                }),
                model3d: extrude_section(&section2d, length),
                section2d,
                plan2d,
                quantities,
                analysis: json!({
                    "method": "Indicative pavement layers from the subgrade CBR. Not a pavement design",
                    "subgrade_cbr": cbr,
                    "pavement_depth_m": round_to(total_t, 3),
                    "lane_width_m": round_to(lane_width, 2),
                }),
                margin: None,
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Stormwater pipe (long section)
// ---------------------------------------------------------------------------

/// Standard concrete pipe bores in millimetres, smallest first.
const PIPE_BORES_MM: [u32; 9] = [150, 225, 300, 375, 450, 525, 600, 750, 900];
const PIPE_MANNING_N: f64 = 0.013; // concrete pipe
const PIPE_MAX_FILL: f64 = 0.8; // the design flow is sized to run at most 80% full
const PIPE_WALL_FRACTION: f64 = 0.1; // wall thickness as a fraction of the bore (indicative)
const PIPE_BEDDING: f64 = 0.15; // m of bedding under the pipe
const MANHOLE_SPACING: f64 = 100.0; // m, maximum (indicative)
const MANHOLE_RATE: f64 = 4500.0; // $ each, supply and install (indicative)
const MANHOLE_CONCRETE_M3: f64 = 1.0;
const MANHOLE_HALF_WIDTH: f64 = 0.6;

/// Indicative supply rate for reinforced concrete pipe, $ per metre, by bore.
fn pipe_rate(bore_mm: u32) -> f64 {
    match bore_mm {
        150 => 140.0,
        225 => 190.0,
        300 => 240.0,
        375 => 320.0,
        450 => 400.0,
        525 => 470.0,
        600 => 560.0,
        750 => 760.0,
        _ => 980.0,
    }
}

/// Full-bore flow (m³/s) and velocity (m/s) by Manning's equation, for a bore in metres and a
/// grade in per cent.
fn full_bore(bore_m: f64, grade_pct: f64) -> (f64, f64) {
    let velocity = (bore_m / 4.0).powf(2.0 / 3.0) * (grade_pct / 100.0).sqrt() / PIPE_MANNING_N;
    let area = std::f64::consts::PI * bore_m * bore_m / 4.0;
    (velocity * area, velocity)
}

fn pipe_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let flow_l = number(p, "design_flow_l_s", 150.0, 1.0, 5000.0, "Design flow")?;
    let grade = number(p, "slope_percent", 1.0, 0.1, 20.0, "Grade")?;
    let length = number(p, "length", 100.0, 5.0, 2000.0, "Pipe length")?;
    let cover = number(p, "cover", 1.0, 0.45, 10.0, "Cover")?;
    let flow = flow_l / 1000.0;

    let first = PIPE_BORES_MM
        .iter()
        .position(|&bore| PIPE_MAX_FILL * full_bore(bore as f64 / 1000.0, grade).0 >= flow)
        .ok_or_else(|| {
            "No standard pipe size carries this flow at this grade. Lower the flow or steepen the grade"
                .to_string()
        })?;
    let last = PIPE_BORES_MM.len() - 1;
    // (name, variant, bore index, cover). Robust takes the next two sizes and at least 1.2 m cover.
    let variants: [(&str, &str, usize, f64); 3] = [
        ("Economy", "economy", first, cover),
        ("Balanced", "balanced", (first + 1).min(last), cover),
        ("Robust", "robust", (first + 2).min(last), cover.max(1.2)),
    ];

    let n_manholes = (length / MANHOLE_SPACING).ceil() as u32 + 1;
    let drop = grade * length / 100.0; // fall of the invert over the length

    Ok(variants
        .into_iter()
        .map(|(name, variant, idx, cover)| {
            let bore_mm = PIPE_BORES_MM[idx];
            let bore = bore_mm as f64 / 1000.0;
            let wall = PIPE_WALL_FRACTION * bore;
            let outer = bore + 2.0 * wall;
            let (q_full, v_full) = full_bore(bore, grade);
            let ground = outer + cover; // flat ground, so cover is measured at the upstream end
            let capacity_pct = 100.0 * flow / q_full;
            let mh_x: Vec<f64> = (0..n_manholes)
                .map(|i| length * f64::from(i) / f64::from(n_manholes - 1))
                .collect();

            let mut section2d = vec![
                polygon(
                    &[[0.0, -PIPE_BEDDING], [length, -drop - PIPE_BEDDING], [length, ground], [0.0, ground]],
                    "soil",
                    "Trench backfill",
                ),
                polygon(
                    &[[0.0, -PIPE_BEDDING], [length, -drop - PIPE_BEDDING], [length, 0.0], [0.0, 0.0]],
                    "aggregate",
                    "Bedding",
                ),
                polygon(
                    &[[0.0, 0.0], [length, -drop], [length, -drop + outer], [0.0, outer]],
                    "concrete",
                    "Pipe wall",
                ),
                polygon(
                    &[[0.0, wall], [length, -drop + wall], [length, -drop + wall + bore], [0.0, wall + bore]],
                    "void",
                    "Bore",
                ),
                line([-2.0, ground], [length + 2.0, ground], "ground"),
                dimension([0.0, outer], [0.0, ground], &format!("{} cover", metres(cover)), 0.0),
                dimension([-0.6, wall], [-0.6, wall + bore], &format!("DN{bore_mm}"), 0.0),
                label([length / 2.0, ground + 0.3], &format!("Grade {grade:.2}% over {}", metres(length))),
            ];
            for &x in &mh_x {
                let base = -grade * x / 100.0 - PIPE_BEDDING;
                section2d.push(polygon(
                    &rect(x - MANHOLE_HALF_WIDTH, base, x + MANHOLE_HALF_WIDTH, ground),
                    "concrete",
                    "Manhole",
                ));
            }

            let mut plan2d = vec![
                polygon(&rect(0.0, -outer / 2.0, length, outer / 2.0), "concrete", "Pipe wall"),
                polygon(&rect(0.0, -bore / 2.0, length, bore / 2.0), "void", "Bore"),
                line([0.0, 0.0], [length, 0.0], "hidden"),
                dimension(
                    [0.0, -outer / 2.0 - 0.6],
                    [length, -outer / 2.0 - 0.6],
                    &metres(length),
                    0.0,
                ),
                dimension([length + 0.6, -bore / 2.0], [length + 0.6, bore / 2.0], &format!("DN{bore_mm}"), 0.0),
            ];
            for &x in &mh_x {
                plan2d.push(polygon(
                    &rect(x - MANHOLE_HALF_WIDTH, -MANHOLE_HALF_WIDTH, x + MANHOLE_HALF_WIDTH, MANHOLE_HALF_WIDTH),
                    "concrete",
                    "Manhole",
                ));
            }

            // The 3D pipe runs at its mid-length level, since prisms are horizontal. The grade is in
            // the long section.
            let mid_bottom = -drop / 2.0;
            let mut model3d = vec![
                prism(
                    &rect(-(outer / 2.0 + 0.3), mid_bottom - PIPE_BEDDING, outer / 2.0 + 0.3, ground),
                    length,
                    "soil",
                    "Trench backfill",
                    0.25,
                ),
                prism_with_hole(
                    &circle([0.0, mid_bottom + outer / 2.0], outer / 2.0, 24),
                    &circle([0.0, mid_bottom + outer / 2.0], bore / 2.0, 24),
                    length,
                    "concrete",
                    "Pipe",
                ),
            ];
            for &x in &mh_x {
                model3d.push(prism_at(
                    &rect(-MANHOLE_HALF_WIDTH, mid_bottom - PIPE_BEDDING, MANHOLE_HALF_WIDTH, ground),
                    x - MANHOLE_HALF_WIDTH,
                    2.0 * MANHOLE_HALF_WIDTH,
                    "concrete",
                    "Manhole",
                    1.0,
                ));
            }

            let trench_width = outer + 0.6;
            let quantities = Quantities {
                excavation_m3: trench_width * (ground + drop / 2.0 + PIPE_BEDDING) * length,
                aggregate_m3: (outer + 0.2) * PIPE_BEDDING * length,
                pipe_m: length,
                pipe_bore_mm: bore_mm,
                pipe_concrete_m3: std::f64::consts::PI / 4.0 * (outer * outer - bore * bore) * length
                    + f64::from(n_manholes) * MANHOLE_CONCRETE_M3,
                manholes: n_manholes,
                ..Quantities::default()
            };

            Built {
                name,
                variant,
                params: json!({
                    "design_flow_l_s": flow_l, "slope_percent": grade, "length": length,
                    "cover": cover, "bore_mm": bore_mm, "manholes": n_manholes,
                }),
                compliance_params: json!({
                    "diameter_mm": bore_mm, "slope_percent": grade, "depth_m": cover,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Manning's equation for full-bore flow, n = 0.013. The design flow must run at no more than 80% full",
                    "capacity_full_l_s": round_to(q_full * 1000.0, 1),
                    "design_flow_percent_full": round_to(capacity_pct, 1),
                    "full_bore_velocity_m_s": round_to(v_full, 2),
                }),
                margin: Some(PIPE_MAX_FILL * q_full / flow),
                extra_checks: vec![
                    ExtraCheck {
                        code: "GEN-P1",
                        name: "Full-bore velocity",
                        standard: "Design practice: 0.6 to 6 m/s",
                        ok: (0.6..=6.0).contains(&v_full),
                        message: format!("Full-bore velocity {v_full:.2} m/s"),
                        value: round_to(v_full, 2),
                        limit: 6.0,
                    },
                    ExtraCheck {
                        code: "GEN-P2",
                        name: "Capacity at design flow",
                        standard: "Manning's equation, n = 0.013",
                        ok: capacity_pct <= PIPE_MAX_FILL * 100.0,
                        message: format!("Design flow runs {capacity_pct:.0}% full, 80% maximum"),
                        value: round_to(capacity_pct, 1),
                        limit: 80.0,
                    },
                ],
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Detention pond (in-ground, square on plan, 1 in 3 batters)
// ---------------------------------------------------------------------------

const POND_BATTER: f64 = 3.0; // horizontal run per metre of depth (1 in 3)
const POND_MIN_BASE: f64 = 2.0;
const POND_PERVIOUS_C: f64 = 0.3;
const POND_IMPERVIOUS_C: f64 = 0.9;
const POND_OUTLET_CONCRETE_M3: f64 = 1.5;
const POND_OUTLET_FORMWORK_M2: f64 = 6.0;

fn pond_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let area = number(p, "catchment_ha", 5.0, 0.1, 500.0, "Catchment area")?;
    let impervious = number(p, "impervious_pct", 60.0, 0.0, 100.0, "Impervious area")?;
    let c_pre = number(
        p,
        "pre_development_c",
        0.3,
        0.05,
        0.9,
        "Pre-development runoff coefficient",
    )?;
    let intensity = number(
        p,
        "design_intensity_mm_h",
        50.0,
        5.0,
        300.0,
        "Design rainfall intensity",
    )?;
    let duration = number(
        p,
        "storm_duration_min",
        60.0,
        10.0,
        1440.0,
        "Storm duration",
    )?;

    let f = impervious / 100.0;
    let c_post = POND_PERVIOUS_C * (1.0 - f) + POND_IMPERVIOUS_C * f;
    // Rational method: Q (m³/s) = C × i (mm/h) × A (ha) / 360.
    let q_pre = c_pre * intensity * area / 360.0;
    let q_post = c_post * intensity * area / 360.0;
    let excess = q_post - q_pre;
    if excess <= 0.0 {
        return Err(
            "Post-development runoff is not higher than pre-development, so no detention is needed. Check the impervious area and the pre-development coefficient"
                .to_string(),
        );
    }
    // Constant-intensity storage: the excess peak flow runs in for the whole storm.
    let required = excess * duration * 60.0;

    // (name, variant, depth, volume factor). Factors add freeboard and sediment allowance.
    let variants: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 2.0, 1.0),
        ("Balanced", "balanced", 1.8, 1.2),
        ("Robust", "robust", 1.5, 1.5),
    ];

    Ok(variants
        .into_iter()
        .map(|(name, variant, depth, factor)| {
            let need = required * factor;
            // Square frustum with base s, top t = s + 6d and depth d: V = d/3 (s² + t² + s·t).
            // Solving for s gives s = sqrt(V/d − 3d²) − 3d.
            let root = need / depth - 3.0 * depth * depth;
            let base = if root > 0.0 {
                (root.sqrt() - POND_BATTER * depth).max(POND_MIN_BASE)
            } else {
                POND_MIN_BASE
            };
            let top = base + 2.0 * POND_BATTER * depth;
            let volume = depth / 3.0 * (base * base + top * top + base * top);
            let (th, sb) = (top / 2.0, base / 2.0);
            let far = th + 2.0;

            let section2d = vec![
                polygon(&rect(-far, -depth - 1.0, far, 0.0), "soil", "Ground"),
                polygon(&[[-th, 0.0], [-sb, -depth], [sb, -depth], [th, 0.0]], "void", "Storage"),
                line([-far, 0.0], [far, 0.0], "ground"),
                polygon(&rect(-th - 1.5, -1.0, -th - 0.3, 0.0), "concrete", "Outlet chamber"),
                dimension([th + 0.5, 0.0], [th + 0.5, -depth], &format!("{} deep", metres(depth)), 0.0),
                dimension(
                    [-sb, -depth - 0.4],
                    [sb, -depth - 0.4],
                    &format!("{} base", metres(base)),
                    0.0,
                ),
                dimension([-th, 0.4], [th, 0.4], &format!("{} top", metres(top)), 0.0),
                label([0.0, -depth / 2.0], &format!("Storage {volume:.0} m³")),
            ];
            let plan2d = vec![
                polygon(&rect(-th, -th, th, th), "soil", "Pond top"),
                polygon(&rect(-sb, -sb, sb, sb), "void", "Pond base"),
                polygon(&rect(-th - 1.5, -0.6, -th - 0.3, 0.6), "concrete", "Outlet chamber"),
                dimension([-th, -th - 0.8], [th, -th - 0.8], &metres(top), 0.0),
            ];

            // The 3D pond is the section extruded across the pond, so its ends are square.
            // The middle block is cut by the pond. The blocks either side are plain ground.
            let hole = [[-sb, -depth], [sb, -depth], [th + 1.5, 0.5], [-th - 1.5, 0.5]];
            let outer = rect(-far, -depth - 1.0, far, 1.0);
            let model3d = vec![
                json!({
                    "kind": "prism", "profile": outer, "holes": [hole], "z0": -th, "length": top,
                    "material": "soil", "label": "Ground", "opacity": 0.25,
                }),
                prism_at(&outer, -far, far - th, "soil", "Ground", 0.25),
                prism_at(&outer, th, far - th, "soil", "Ground", 0.25),
                prism_at(
                    &rect(-th - 1.5, -1.0, -th - 0.3, 0.0),
                    -0.6,
                    1.2,
                    "concrete",
                    "Outlet chamber",
                    1.0,
                ),
            ];

            let quantities = Quantities {
                concrete_m3: POND_OUTLET_CONCRETE_M3,
                rebar_kg: POND_OUTLET_CONCRETE_M3 * 60.0,
                formwork_m2: POND_OUTLET_FORMWORK_M2,
                excavation_m3: volume,
                grassing_m2: top * top,
                ..Quantities::default()
            };

            Built {
                name,
                variant,
                params: json!({
                    "catchment_ha": area, "impervious_pct": impervious,
                    "pre_development_c": c_pre, "design_intensity_mm_h": intensity,
                    "storm_duration_min": duration, "depth": depth,
                    "base_m": round_to(base, 2), "top_m": round_to(top, 2),
                }),
                compliance_params: json!({
                    "batter_h": POND_BATTER, "depth_m": depth,
                    "storage_m3": volume, "required_m3": required,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Constant-intensity storage: excess peak flow × storm duration. Simplified, not a hydrograph model",
                    "pre_development_l_s": round_to(q_pre * 1000.0, 1),
                    "post_development_l_s": round_to(q_post * 1000.0, 1),
                    "post_development_c": round_to(c_post, 2),
                    "required_storage_m3": round_to(required, 1),
                    "storage_provided_m3": round_to(volume, 1),
                }),
                margin: Some(volume / required),
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Culvert pipe (circular, under an embankment)
// ---------------------------------------------------------------------------

const CULVERT_BORES_MM: [u32; 8] = [375, 450, 600, 750, 900, 1050, 1200, 1500];
const CULVERT_BEDDING_M: f64 = 0.15; // granular bedding under the pipe
const CULVERT_WALL_FRACTION: f64 = 0.1; // pipe wall as a share of the bore
const CULVERT_REBAR_KG_M3: f64 = 110.0;
const HEADWALL_CONCRETE_M3: f64 = 0.5; // 2.0 m wide, 1.0 m high, 0.25 m thick
const HEADWALL_FACE_M2: f64 = 2.0;

/// A circular pipe culvert under an embankment, with a headwall at each end. Three alternatives,
/// each the smallest standard bore that carries the design flow with its own margin. Full-bore
/// Manning flow only: inlet and outlet control, headwater and scour are not modelled.
fn culvert_pipe_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let flow = number(p, "design_flow_m3s", 2.0, 0.05, 40.0, "Design flow")?;
    let length = number(p, "length", 20.0, 3.0, 200.0, "Length")?;
    let cover = number(p, "cover", 0.8, 0.3, 6.0, "Cover over the pipe")?;
    let grade = number(p, "grade_pct", 1.0, 0.1, 15.0, "Grade")?;

    let variants: [(&str, &str, f64); 3] = [
        ("Economy", "economy", 1.0),
        ("Balanced", "balanced", 1.25),
        ("Robust", "robust", 1.5),
    ];
    let largest = CULVERT_BORES_MM[CULVERT_BORES_MM.len() - 1];

    Ok(variants
        .into_iter()
        .map(|(name, variant, factor)| {
            let needed = flow * factor;
            // The largest standard bore if none is big enough. That alternative then fails the check.
            let bore_mm = CULVERT_BORES_MM
                .iter()
                .copied()
                .find(|&b| full_bore(b as f64 / 1000.0, grade).0 >= needed)
                .unwrap_or(largest);
            let bore = bore_mm as f64 / 1000.0;
            let (capacity, velocity) = full_bore(bore, grade);
            let margin = capacity / flow;

            let outer = bore / 2.0 + CULVERT_WALL_FRACTION * bore;
            let pipe_concrete_m3 = std::f64::consts::PI * (outer * outer - (bore / 2.0) * (bore / 2.0)) * length;
            let headwalls_m3 = 2.0 * HEADWALL_CONCRETE_M3;
            let quantities = Quantities {
                concrete_m3: headwalls_m3,
                rebar_kg: headwalls_m3 * CULVERT_REBAR_KG_M3,
                formwork_m2: 2.0 * 2.0 * HEADWALL_FACE_M2,
                excavation_m3: (bore + 1.2) * (bore / 2.0 + CULVERT_BEDDING_M) * length,
                aggregate_m3: (bore + 0.6) * CULVERT_BEDDING_M * length,
                pipe_m: length,
                pipe_bore_mm: bore_mm,
                pipe_concrete_m3,
                ..Quantities::default()
            };

            // Natural ground at y = 0, the pipe on its bedding, and the embankment to the crest.
            let centre_y = CULVERT_BEDDING_M + bore / 2.0;
            let crest = CULVERT_BEDDING_M + bore + cover;
            let half = bore / 2.0 + 4.0;
            let section2d = vec![
                polygon(&rect(-half, 0.0, half, crest), "soil", "Embankment"),
                polygon(&circle([0.0, centre_y], bore / 2.0, 24), "concrete", "Pipe"),
                line([-half - 1.0, 0.0], [half + 1.0, 0.0], "ground"),
                line([-half, crest], [half, crest], "ground"),
                dimension([half + 0.5, crest - cover], [half + 0.5, crest], &format!("{} cover", metres(cover)), 0.0),
                dimension([-bore / 2.0, -0.5], [bore / 2.0, -0.5], &format!("{} bore", metres(bore)), 0.0),
            ];
            let plan2d = vec![
                polygon(&rect(-bore / 2.0, 0.0, bore / 2.0, length), "concrete", "Pipe"),
                polygon(&rect(-bore / 2.0 - 0.25, -0.25, bore / 2.0 + 0.25, 0.0), "concrete", "Headwall"),
                polygon(&rect(-bore / 2.0 - 0.25, length, bore / 2.0 + 0.25, length + 0.25), "concrete", "Headwall"),
                dimension([bore / 2.0 + 1.0, 0.0], [bore / 2.0 + 1.0, length], &format!("{} long", metres(length)), 0.0),
            ];
            let model3d = vec![
                prism(&rect(-half, 0.0, half, crest), length, "soil", "Embankment", 0.35),
                prism(&circle([0.0, centre_y], bore / 2.0, 24), length, "concrete", "Pipe", 1.0),
            ];

            Built {
                name,
                variant,
                params: json!({
                    "design_flow_m3s": flow, "length": length, "cover": cover,
                    "grade_pct": grade, "diameter_mm": bore_mm,
                }),
                compliance_params: json!({
                    "design_flow_m3s": flow,
                    "capacity_margin": round_to(margin, 3),
                    "velocity_m_s": round_to(velocity, 2),
                    "cover": cover,
                    "diameter_mm": bore_mm,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Full-bore Manning flow, n = 0.013. Inlet and outlet control, headwater and scour are not modelled.",
                    "capacity_m3s": round_to(capacity, 2),
                    "design_flow_m3s": flow,
                    "velocity_m_s": round_to(velocity, 2),
                    "bore_mm": bore_mm,
                }),
                margin: Some(margin),
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Pump station wet well
// ---------------------------------------------------------------------------

const WET_WELL_WALL_M: f64 = 0.3;
const WET_WELL_BASE_M: f64 = 0.4;
const WET_WELL_MIN_DIA_M: f64 = 1.2;
const WET_WELL_REBAR_KG_M3: f64 = 110.0;

/// A circular wet well for a single on/off duty pump running at twice the inflow. The volume is
/// Q × T / 4 for a cycle time T, which the alternatives vary. Pumps, pipework, valves and electrical
/// are not sized or priced.
fn pump_station_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let inflow = number(p, "inflow_l_s", 10.0, 1.0, 500.0, "Inflow")?;
    let active = number(p, "active_depth_m", 2.0, 0.5, 6.0, "Active depth")?;
    let depth = number(p, "well_depth_m", 4.0, 1.5, 12.0, "Well depth")?;
    if depth < active + 0.5 {
        return Err("Well depth must be at least the active depth plus 0.5 m".to_string());
    }

    // Name, variant, design cycle time (min), and a standby pump.
    let variants: [(&str, &str, f64, bool); 3] = [
        ("Economy", "economy", 10.0, false),
        ("Balanced", "balanced", 15.0, true),
        ("Robust", "robust", 20.0, true),
    ];

    Ok(variants
        .into_iter()
        .map(|(name, variant, cycle_min, standby)| {
            let pump_m3s = 2.0 * inflow / 1000.0;
            let required = pump_m3s * cycle_min * 60.0 / 4.0;
            let dia = round_up((4.0 * required / (active * std::f64::consts::PI)).sqrt(), 0.1)
                .max(WET_WELL_MIN_DIA_M);
            let volume = std::f64::consts::PI * dia * dia / 4.0 * active;
            let actual_cycle_min = volume * 4.0 / pump_m3s / 60.0;
            let starts_per_hour = 60.0 / actual_cycle_min;

            let outer = dia / 2.0 + WET_WELL_WALL_M;
            let ring = std::f64::consts::PI * (outer * outer - (dia / 2.0) * (dia / 2.0));
            let concrete_m3 = ring * depth + std::f64::consts::PI * outer * outer * WET_WELL_BASE_M;
            let quantities = Quantities {
                concrete_m3,
                rebar_kg: concrete_m3 * WET_WELL_REBAR_KG_M3,
                formwork_m2: 2.0 * std::f64::consts::PI * (outer + dia / 2.0) * depth,
                excavation_m3: std::f64::consts::PI * (outer + 0.8) * (outer + 0.8) * (depth + WET_WELL_BASE_M),
                ..Quantities::default()
            };

            // Ground at y = 0; the well goes down to the top of its base.
            let pump_off = -(depth - active);
            let section2d = vec![
                polygon(&rect(-outer, -depth, -dia / 2.0, 0.0), "concrete", "Wet well wall"),
                polygon(&rect(dia / 2.0, -depth, outer, 0.0), "concrete", "Wet well wall"),
                polygon(&rect(-outer, -depth - WET_WELL_BASE_M, outer, -depth), "concrete", "Base slab"),
                line([-dia / 2.0, pump_off], [dia / 2.0, pump_off], "ground"),
                dimension([outer + 0.5, pump_off], [outer + 0.5, -depth], &format!("{} active", metres(active)), 0.0),
                label([0.0, pump_off + 0.2], "Pump-on level"),
            ];
            let plan2d = vec![
                polygon(&circle([0.0, 0.0], outer, 32), "concrete", "Wet well wall"),
                dimension([-dia / 2.0, -outer - 0.5], [dia / 2.0, -outer - 0.5], &format!("{} inside", metres(dia)), 0.0),
            ];
            // The section is extruded across the well's width, so the 3D model is a block, not a
            // cylinder. The assumptions say so.
            let model3d = vec![prism(
                &rect(-outer, -depth - WET_WELL_BASE_M, outer, 0.0),
                2.0 * outer,
                "concrete",
                "Wet well",
                1.0,
            )];

            Built {
                name,
                variant,
                params: json!({
                    "inflow_l_s": inflow, "active_depth_m": active, "well_depth_m": depth,
                    "cycle_min": cycle_min, "standby_pump": standby,
                    "well_diameter_m": round_to(dia, 2),
                }),
                compliance_params: json!({
                    "inflow_l_s": inflow,
                    "cycle_min": round_to(actual_cycle_min, 2),
                    "starts_per_hour": round_to(starts_per_hour, 2),
                    "standby_pump": standby,
                    "well_diameter_m": round_to(dia, 2),
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Single on/off duty pump at twice the inflow. Wet well volume = Q × T / 4. Pumps, pipework, valves and electrical are not sized or priced.",
                    "pump_rate_l_s": round_to(pump_m3s * 1000.0, 1),
                    "design_cycle_min": cycle_min,
                    "actual_cycle_min": round_to(actual_cycle_min, 1),
                    "starts_per_hour": round_to(starts_per_hour, 1),
                    "wet_well_volume_m3": round_to(volume, 2),
                }),
                margin: None,
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Swale and rain garden
// ---------------------------------------------------------------------------

const SWALE_BOTTOM_M: f64 = 0.5;
const SWALE_SIDE_SLOPE: f64 = 3.0; // horizontal per vertical
const SWALE_INFILTRATION_M_H: f64 = 0.2;
const SWALE_VEGETATION_LIMIT_M_S: f64 = 0.5;
const RAIN_GARDEN_MEDIA_M: f64 = 0.5;

/// A grassed swale sized for the rational-method peak flow. The economy and balanced options differ
/// in design velocity. The robust option is a rain garden: the same swale on 0.5 m of filter media.
fn swale_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let area_ha = number(p, "catchment_ha", 2.0, 0.05, 200.0, "Catchment")?;
    let impervious = number(p, "impervious_pct", 60.0, 0.0, 100.0, "Impervious share")? / 100.0;
    let intensity = number(
        p,
        "design_intensity_mm_h",
        25.0,
        1.0,
        200.0,
        "Design rainfall intensity",
    )?;
    let length = number(p, "length", 60.0, 5.0, 1000.0, "Length")?;

    // Rational method: runoff coefficients 0.3 pervious and 0.9 impervious; Q (m³/s) = C i A / 360.
    let runoff_c = 0.3 * (1.0 - impervious) + 0.9 * impervious;
    let flow = runoff_c * intensity * area_ha / 360.0;

    // Name, variant, design velocity (m/s), and rain garden media.
    let variants: [(&str, &str, f64, bool); 3] = [
        ("Economy", "economy", 0.45, false),
        ("Balanced", "balanced", 0.3, false),
        ("Robust", "robust", 0.3, true),
    ];

    Ok(variants
        .into_iter()
        .map(|(name, variant, velocity, media)| {
            let area = flow / velocity;
            let b = SWALE_BOTTOM_M;
            let z = SWALE_SIDE_SLOPE;
            // Trapezoid area (b + z d) d = A, solved for the depth d.
            let depth = (-b + (b * b + 4.0 * z * area).sqrt()) / (2.0 * z);
            let top = b + 2.0 * z * depth;
            // Capacity at the vegetation limit, over the design flow.
            let margin = area * SWALE_VEGETATION_LIMIT_M_S / flow;
            let drain_hours = depth / SWALE_INFILTRATION_M_H;
            let media_m3 = if media { b * RAIN_GARDEN_MEDIA_M * length } else { 0.0 };
            let quantities = Quantities {
                excavation_m3: (area + if media { b * RAIN_GARDEN_MEDIA_M } else { 0.0 }) * length,
                aggregate_m3: media_m3,
                grassing_m2: top * length,
                ..Quantities::default()
            };

            let outline = vec![[-top / 2.0, 0.0], [top / 2.0, 0.0], [b / 2.0, -depth], [-b / 2.0, -depth]];
            let mut section2d = vec![
                line([-top, 0.0], [top, 0.0], "ground"),
                polygon(&outline, "soil", "Swale"),
                dimension([-top / 2.0, 0.4], [top / 2.0, 0.4], &format!("{} top width", metres(top)), 0.0),
                dimension([b / 2.0 + 0.4, 0.0], [b / 2.0 + 0.4, -depth], &format!("{} deep", metres(depth)), 0.0),
            ];
            if media {
                section2d.push(polygon(
                    &rect(-b / 2.0, -depth - RAIN_GARDEN_MEDIA_M, b / 2.0, -depth),
                    "aggregate",
                    "Filter media",
                ));
            }
            let plan2d = vec![
                polygon(&rect(-top / 2.0, 0.0, top / 2.0, length), "soil", "Swale"),
                dimension([top / 2.0 + 0.5, 0.0], [top / 2.0 + 0.5, length], &format!("{} long", metres(length)), 0.0),
            ];
            let mut model3d = vec![prism(&outline, length, "soil", "Swale", 0.8)];
            if media {
                model3d.push(prism(
                    &rect(-b / 2.0, -depth - RAIN_GARDEN_MEDIA_M, b / 2.0, -depth),
                    length,
                    "aggregate",
                    "Filter media",
                    1.0,
                ));
            }

            Built {
                name,
                variant,
                params: json!({
                    "catchment_ha": area_ha, "impervious_pct": impervious * 100.0,
                    "design_intensity_mm_h": intensity, "length": length,
                    "design_velocity_m_s": velocity, "rain_garden": media,
                }),
                compliance_params: json!({
                    "velocity_m_s": velocity,
                    "capacity_margin": round_to(margin, 3),
                    "drain_hours": round_to(drain_hours, 2),
                    "length_m": length,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Rational method (C 0.3 pervious, 0.9 impervious). Trapezoidal swale, 0.5 m base, 1:3 side slopes.",
                    "runoff_coefficient": round_to(runoff_c, 2),
                    "design_flow_m3s": round_to(flow, 3),
                    "swale_depth_m": round_to(depth, 2),
                    "top_width_m": round_to(top, 2),
                    "drain_hours": round_to(drain_hours, 1),
                }),
                margin: Some(margin),
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Carpark (layout and pavement)
// ---------------------------------------------------------------------------

/// A double-loaded carpark: bays either side of one aisle. The pavement comes from the same
/// subgrade CBR rule as the road, with asphalt thickness set by the traffic category.
fn carpark_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let bays = number(p, "bays", 40.0, 4.0, 500.0, "Bays")?.round();
    let bay_w = number(p, "bay_width_m", 2.5, 2.2, 3.5, "Bay width")?;
    let bay_l = number(p, "bay_length_m", 5.4, 4.8, 6.5, "Bay length")?;
    let aisle = number(p, "aisle_width_m", 6.0, 3.5, 9.0, "Aisle width")?;
    let cbr = number(p, "subgrade_cbr", 4.0, 1.0, 30.0, "Subgrade CBR")?;

    // Name, variant, asphalt thickness (mm), and extra basecourse share.
    let variants: [(&str, &str, f64, f64); 3] = [
        ("Economy", "economy", 40.0, 0.0),
        ("Balanced", "balanced", 50.0, 0.0),
        ("Robust", "robust", 80.0, 0.2),
    ];
    let rows = (bays / 2.0).ceil();
    let width = 2.0 * bay_l + aisle;
    let length = rows * bay_w;
    let area = width * length;
    let (subbase, basecourse) = pavement_layers(cbr);

    Ok(variants
        .into_iter()
        .map(|(name, variant, asphalt_mm, extra)| {
            let asphalt = asphalt_mm / 1000.0;
            let base_part = basecourse * (1.0 + extra);
            let sub_part = subbase * (1.0 + extra);
            let depth = asphalt + base_part + sub_part;
            let quantities = Quantities {
                asphalt_m3: area * asphalt,
                pavement_m3: area * (base_part + sub_part),
                excavation_m3: area * depth,
                ..Quantities::default()
            };

            // Surface at y = 0 and the layers down to subgrade.
            let base_top = -asphalt;
            let sub_top = -(asphalt + base_part);
            let sub_bottom = -depth;
            let section2d = vec![
                polygon(&rect(-1.0, sub_bottom - 1.0, width + 1.0, sub_bottom), "soil", "Subgrade"),
                polygon(&rect(0.0, sub_bottom, width, sub_top), "aggregate", "Subbase"),
                polygon(&rect(0.0, sub_top, width, base_top), "aggregate", "Basecourse"),
                polygon(&rect(0.0, base_top, width, 0.0), "asphalt", "Asphalt"),
                dimension([width + 0.5, 0.0], [width + 0.5, sub_bottom], &format!("{} pavement", metres(depth)), 0.0),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, width, length), "asphalt", "Carpark"),
                polygon(&rect(bay_l, 0.0, bay_l + aisle, length), "soil", "Aisle"),
                dimension([0.0, -1.0], [width, -1.0], &format!("{} wide", metres(width)), 0.0),
                dimension([width + 0.8, 0.0], [width + 0.8, length], &format!("{} long", metres(length)), 0.0),
            ];
            let model3d = vec![
                prism(&rect(0.0, base_top, width, 0.0), length, "asphalt", "Asphalt", 1.0),
                prism(&rect(0.0, sub_bottom, width, base_top), length, "aggregate", "Pavement base", 1.0),
            ];

            Built {
                name,
                variant,
                params: json!({
                    "bays": bays, "bay_width_m": bay_w, "bay_length_m": bay_l,
                    "aisle_width_m": aisle, "subgrade_cbr": cbr, "asphalt_mm": asphalt_mm,
                }),
                compliance_params: json!({
                    "bay_width_m": bay_w,
                    "aisle_width_m": aisle,
                    "subgrade_cbr": cbr,
                    "asphalt_mm": asphalt_mm,
                    "stalls": rows * 2.0,
                    "bays": bays,
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Pavement layers from the subgrade CBR, as for roads. Asphalt by traffic category. Drainage, kerbs and line marking are not designed.",
                    "stalls_provided": rows * 2.0,
                    "pavement_depth_m": round_to(depth, 3),
                }),
                margin: None,
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

/// The templates that can be generated, with the parameter form for each.
pub fn templates() -> Value {
    let num = |id: &str, name: &str, value: f64, min: f64, max: f64, step: f64, unit: &str| json!({"id": id, "name": name, "type": "number", "value": value, "min": min, "max": max, "step": step, "unit": unit});
    let select = |id: &str, name: &str, value: &str, options: &[&str]| json!({"id": id, "name": name, "type": "select", "value": value, "options": options});
    json!([
        {
            "id": "retaining_wall", "name": "Retaining wall", "category": "Ground and structures",
            "standard": "AS 4678-2002",
            "parameters": [
                num("height", "Retained height", 3.0, 0.5, 12.0, 0.1, "m"),
                num("length", "Wall length", 20.0, 1.0, 200.0, 1.0, "m"),
                select("material", "Wall type", "concrete", &["concrete", "gabion", "block", "stone", "crib", "timber", "sheet_pile", "vinyl", "soldier_pile", "soldier_anchored", "mse", "soil_nail", "counterfort"]),
                select("soil_type", "Backfill", "granular", &["granular", "clay", "silt", "rock"]),
                num("surcharge_kpa", "Surcharge", 5.0, 0.0, 50.0, 1.0, "kPa"),
                {"id": "water_table", "name": "High water table", "type": "boolean", "value": false},
            ],
        },
        {
            "id": "strip_foundation", "name": "Strip foundation", "category": "Ground and structures",
            "standard": "AS 2870-2011",
            "parameters": [
                num("load_kn_per_m", "Applied load", 150.0, 10.0, 2000.0, 10.0, "kN/m"),
                num("bearing_capacity_kpa", "Allowable bearing", 150.0, 25.0, 1000.0, 5.0, "kPa"),
                num("wall_thickness", "Wall thickness", 0.2, 0.1, 1.0, 0.05, "m"),
                num("depth", "Foundation depth", 0.8, 0.3, 5.0, 0.1, "m"),
                num("length", "Footing length", 20.0, 1.0, 500.0, 1.0, "m"),
            ],
        },
        {
            "id": "box_culvert", "name": "Box culvert", "category": "Three waters",
            "standard": "AS/NZS 1597.2",
            "parameters": [
                num("span", "Clear span", 2.4, 0.6, 6.0, 0.1, "m"),
                num("height", "Internal height", 1.8, 0.6, 4.0, 0.1, "m"),
                num("cover", "Fill cover", 1.0, 0.0, 10.0, 0.1, "m"),
                num("length", "Barrel length", 10.0, 1.0, 100.0, 1.0, "m"),
            ],
        },
        {
            "id": "road_cross_section", "name": "Road cross-section", "category": "Transport",
            "standard": "Design practice (indicative)",
            "parameters": [
                num("carriageway_width", "Carriageway width", 7.0, 4.0, 20.0, 0.5, "m"),
                num("lanes", "Lanes", 2.0, 1.0, 4.0, 1.0, ""),
                num("footpath_width", "Footpath width (0 for none)", 1.5, 0.0, 4.0, 0.1, "m"),
                {"id": "footpath_both", "name": "Footpaths on both sides", "type": "boolean", "value": false},
                {"id": "kerb", "name": "Kerb and channel", "type": "boolean", "value": true},
                num("subgrade_cbr", "Subgrade CBR", 5.0, 1.0, 30.0, 0.5, "%"),
                num("length", "Road length", 100.0, 5.0, 2000.0, 5.0, "m"),
            ],
        },
        {
            "id": "stormwater_pipe", "name": "Stormwater pipeline", "category": "Three waters",
            "standard": "AS/NZS 3500.3",
            "parameters": [
                num("design_flow_l_s", "Design flow", 150.0, 1.0, 5000.0, 5.0, "L/s"),
                num("slope_percent", "Grade", 1.0, 0.1, 20.0, 0.1, "%"),
                num("length", "Pipe length", 100.0, 5.0, 2000.0, 5.0, "m"),
                num("cover", "Cover over pipe", 1.0, 0.45, 10.0, 0.05, "m"),
            ],
        },
        {
            "id": "detention_pond", "name": "Detention pond", "category": "Three waters",
            "standard": "Design practice (indicative)",
            "parameters": [
                num("catchment_ha", "Catchment area", 5.0, 0.1, 500.0, 0.1, "ha"),
                num("impervious_pct", "Impervious area", 60.0, 0.0, 100.0, 1.0, "%"),
                num("pre_development_c", "Pre-development runoff coefficient", 0.3, 0.05, 0.9, 0.05, ""),
                num("design_intensity_mm_h", "Design rainfall intensity", 50.0, 5.0, 300.0, 1.0, "mm/h"),
                num("storm_duration_min", "Storm duration", 60.0, 10.0, 1440.0, 5.0, "min"),
            ],
        },
        {
            "id": "bridge_span", "name": "Bridge span (solid slab)", "category": "Transport",
            "standard": "AS 5100 (indicative)",
            "parameters": [
                num("span", "Span", 20.0, 6.0, 60.0, 0.5, "m"),
                num("deck_width", "Deck width", 8.0, 3.0, 15.0, 0.5, "m"),
                num("live_load_kpa", "Live load", 5.0, 1.0, 20.0, 0.5, "kPa"),
            ],
        },
        {
            "id": "culvert_pipe", "name": "Culvert pipe (circular)", "category": "Transport",
            "standard": "Design practice (indicative); Manning n = 0.013",
            "parameters": [
                num("design_flow_m3s", "Design flow", 2.0, 0.05, 40.0, 0.05, "m³/s"),
                num("length", "Length under embankment", 20.0, 3.0, 200.0, 1.0, "m"),
                num("cover", "Cover over the pipe", 0.8, 0.3, 6.0, 0.1, "m"),
                num("grade_pct", "Grade", 1.0, 0.1, 15.0, 0.1, "%"),
            ],
        },
        {
            "id": "pump_station", "name": "Pump station wet well", "category": "Water and drainage",
            "standard": "Design practice (indicative)",
            "parameters": [
                num("inflow_l_s", "Design inflow", 10.0, 1.0, 500.0, 1.0, "L/s"),
                num("active_depth_m", "Active depth between pump on and off", 2.0, 0.5, 6.0, 0.1, "m"),
                num("well_depth_m", "Well depth below ground", 4.0, 1.5, 12.0, 0.1, "m"),
            ],
        },
        {
            "id": "swale", "name": "Swale and rain garden", "category": "Stormwater",
            "standard": "Rational method (indicative)",
            "parameters": [
                num("catchment_ha", "Catchment area", 2.0, 0.05, 200.0, 0.1, "ha"),
                num("impervious_pct", "Impervious share", 60.0, 0.0, 100.0, 5.0, "%"),
                num("design_intensity_mm_h", "Design rainfall intensity", 25.0, 1.0, 200.0, 1.0, "mm/h"),
                num("length", "Swale length", 60.0, 5.0, 1000.0, 5.0, "m"),
            ],
        },
        {
            "id": "carpark", "name": "Carpark (double-loaded)", "category": "Transport",
            "standard": "AS/NZS 2890.1 (indicative geometry)",
            "parameters": [
                num("bays", "Number of bays", 40.0, 4.0, 500.0, 1.0, ""),
                num("bay_width_m", "Bay width", 2.5, 2.2, 3.5, 0.1, "m"),
                num("bay_length_m", "Bay length", 5.4, 4.8, 6.5, 0.1, "m"),
                num("aisle_width_m", "Aisle width", 6.0, 3.5, 9.0, 0.1, "m"),
                num("subgrade_cbr", "Subgrade CBR", 4.0, 1.0, 30.0, 0.5, "%"),
            ],
        },
    ])
}

/// Generates the alternatives for a template. `Err` carries a message fit for a 422 response.
pub fn generate(template: &str, params: &Value) -> Result<Value, String> {
    if !params.is_object() && !params.is_null() {
        return Err("parameters must be an object".to_string());
    }
    let built = match template {
        "retaining_wall" => wall_alternatives(params)?,
        "strip_foundation" => foundation_alternatives(params)?,
        "box_culvert" => culvert_alternatives(params)?,
        "road_cross_section" => road_alternatives(params)?,
        "stormwater_pipe" => pipe_alternatives(params)?,
        "detention_pond" => pond_alternatives(params)?,
        "bridge_span" => bridge_alternatives(params)?,
        "culvert_pipe" => culvert_pipe_alternatives(params)?,
        "pump_station" => pump_station_alternatives(params)?,
        "swale" => swale_alternatives(params)?,
        "carpark" => carpark_alternatives(params)?,
        other => return Err(format!("Generation is not available for '{other}' yet")),
    };
    Ok(finish(template, built))
}

fn finish(template: &str, built: Vec<Built>) -> Value {
    let costs: Vec<Costing> = built.iter().map(|b| price(&b.quantities)).collect();
    let checks: Vec<Value> = built.iter().map(|b| assess(template, b)).collect();

    let min_cost = costs
        .iter()
        .map(|c| c.total)
        .fold(f64::MAX, f64::min)
        .max(1.0);
    let min_carbon = costs
        .iter()
        .map(|c| c.carbon_kg)
        .fold(f64::MAX, f64::min)
        .max(1.0);

    let scores: Vec<f64> = (0..built.len())
        .map(|i| {
            let compliance_score = checks[i]["compliance_score"].as_f64().unwrap_or(0.0);
            let cost_score = 100.0 * min_cost / costs[i].total.max(1.0);
            let carbon_score = 100.0 * min_carbon / costs[i].carbon_kg.max(1.0);
            let mut score = 0.6 * compliance_score + 0.2 * cost_score + 0.2 * carbon_score;
            if checks[i]["overall"] == "fail" {
                score -= 30.0;
            }
            score.clamp(0.0, 100.0)
        })
        .collect();
    // Only an alternative that does not fail a check can be recommended. If every one fails, none is.
    let best = scores
        .iter()
        .enumerate()
        .filter(|(i, _)| checks[*i]["overall"] != "fail")
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i);

    let alternatives: Vec<Value> = built
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let rating = b
                .margin
                // 1 to 10, the scale the designs API stores. A margin of 1.0 just meets the
                // requirement (7); 1.5 or more is a 10.
                .map(|m| (m.clamp(0.0, 1.5) / 1.5 * 9.0).round() as i64 + 1);
            json!({
                "id": b.variant,
                "name": b.name,
                "variant": b.variant,
                "recommended": best == Some(i),
                "score": round_to(scores[i], 1),
                "parameters": b.params,
                "quantities": b.quantities.to_json(),
                "cost_estimate": round_to(costs[i].total, 0),
                "cost_breakdown": costs[i].lines,
                "carbon_kg": round_to(costs[i].carbon_kg, 0),
                "structural_rating": rating,
                "analysis": b.analysis,
                "compliance": checks[i],
                "geometry": tidy(json!({
                    "section2d": b.section2d,
                    "section_bounds": bounds(&b.section2d),
                    "plan2d": b.plan2d,
                    "plan_bounds": bounds(&b.plan2d),
                    "model3d": b.model3d,
                })),
            })
        })
        .collect();

    json!({
        "template": template,
        "alternatives": alternatives,
        "no_compliant_alternative": best.is_none(),
        "assumptions": assumptions(template),
        "disclaimer": DISCLAIMER,
    })
}

/// Rounds every number in the geometry to 0.1 mm, removing floating-point noise such as
/// `1.6500000000000001`, so a saved copy compares equal to the generated one.
fn tidy(mut value: Value) -> Value {
    fn walk(v: &mut Value) {
        match v {
            Value::Number(n) => {
                if let Some(f) = n.as_f64()
                    && n.is_f64()
                    && let Some(rounded) = serde_json::Number::from_f64(round_to(f, 4))
                {
                    *n = rounded;
                }
            }
            Value::Array(items) => items.iter_mut().for_each(walk),
            Value::Object(map) => map.values_mut().for_each(walk),
            _ => {}
        }
    }
    walk(&mut value);
    value
}

/// Runs the AS/NZS rules, adds this module's own checks, and softens the engineer sign-off
/// result: a generated design is always preliminary, so lack of sign-off is a warning, not a fail.
fn assess(template: &str, b: &Built) -> Value {
    let mut result = compliance::check(template, &b.compliance_params);
    let Some(items) = result.get_mut("results").and_then(Value::as_array_mut) else {
        return result;
    };

    for item in items.iter_mut() {
        let is_signoff = item["code"].as_str().is_some_and(|c| c.ends_with("-EN1"));
        if is_signoff && item["severity"] == "fail" {
            item["severity"] = json!("warning");
            item["message"] = json!(
                "Preliminary design. A chartered engineer must sign it off before construction."
            );
        }
    }
    for extra in &b.extra_checks {
        items.push(json!({
            "code": extra.code, "name": extra.name, "standard": extra.standard,
            "severity": if extra.ok { "pass" } else { "fail" },
            "message": extra.message, "value": extra.value, "limit": extra.limit,
        }));
    }

    let count = |sev: &str| items.iter().filter(|r| r["severity"] == sev).count();
    let (passed, warnings, failures, total) =
        (count("pass"), count("warning"), count("fail"), items.len());
    result["total_checks"] = json!(total);
    result["passed"] = json!(passed);
    result["warnings"] = json!(warnings);
    result["failures"] = json!(failures);
    result["compliance_score"] = json!(if total == 0 {
        0
    } else {
        (100.0 * passed as f64 / total as f64).round() as i64
    });
    result["overall"] = json!(if failures > 0 {
        "fail"
    } else if warnings > 0 {
        "warning"
    } else {
        "pass"
    });
    result
}

fn assumptions(template: &str) -> Vec<&'static str> {
    let mut list = vec![
        "Quantities are taken from the generated geometry.",
        "Rates come from the materials catalogue where it has them. Other rates are indicative NZ figures, not quotes.",
        "Alternatives are scored on compliance (60%), cost (20%) and embodied carbon (20%).",
    ];
    match template {
        "retaining_wall" => list.extend([
            "Rankine active earth pressure on a vertical plane. Passive resistance in front of the wall is ignored.",
            "Soil properties are typical values for each backfill type. Get site-specific values from a geotechnical report.",
            "Concrete walls are cantilever walls with about 90 kg/m³ of reinforcement. Gabion courses step back 250 mm.",
            "Segmental block walls are gravity walls of solid units at 21 kN/m³. They are priced as concrete supply and placement, which overstates the cost of dry-stacked units. Drainage stone behind the blocks is not priced.",
            "Crib walls are stone-filled cells at 19 kN/m³. Only the fill is priced, as granular fill. Crib members are a generic 150 mm of timber over the face, priced as timber (indicative). Precast members are not modelled.",
            "Tied-back soldier piles use a generic free-earth estimate: the anchor takes 60% of the active thrust at a third of the height, and the pile moment is Pa·H/10. They are not designed. Anchored walls need a stability and deflection check.",
            "Vinyl sheet piling (20 MPa), soldier piles (2.5 m centres) and MSE, soil nail and counterfort walls use generic strengths, sections, rates and bond values. They are for comparing options and need finetuning from manufacturer and design data.",
            "Timber poles and sheet piles are cantilever walls. Embedment balances passive resistance, divided by a passive factor of 1.5 to 2.5, against active earth pressure. This is a preliminary embedment, not a deflection or anchored-wall design.",
            "Timber sizing uses 12 MPa allowable bending for treated pine, at 2 m pole spacing with 50 mm lagging. Sheet piling uses 0.9 × 275 MPa. Section tables are indicative, and timber and steel rates are indicative, not quotes.",
            "Stone-faced gravity walls use 22 kN/m³ for dense stone. They are priced as concrete supply and placement, not as stonemasonry. Mortar and drainage are not priced.",
            "A water table is modelled as water behind the wall to half its height, with no drainage relief.",
        ]),
        "strip_foundation" => list.extend([
            "Uniform bearing pressure under the footing. No settlement, shear or moment design.",
            "Reinforcement allowance is 60 kg/m³ of concrete.",
        ]),
        "box_culvert" => list.extend([
            "Wall and slab thickness is a rule of thumb from span and cover. No structural analysis or hydraulic design is done.",
            "Reinforcement allowance is 110 kg/m³ of concrete.",
        ]),
        "road_cross_section" => list.extend([
            "Pavement layers are indicative values for the subgrade CBR. Traffic loading is not considered. A real road needs a pavement design by a chartered engineer.",
            "Kerbs and footpaths are unreinforced. Asphalt, pavement aggregate, kerb and footpath rates are indicative, not quotes.",
            "Excavation is the pavement and footpath zone down to subgrade, with 0.3 m of working room each side.",
            "Lanes are equal width. The crown and camber are not drawn: each layer is flat.",
        ]),
        "stormwater_pipe" => list.extend([
            "Pipe is sized with Manning's equation (n = 0.013) so the design flow runs at no more than 80% full. Pipe walls are 10% of the bore.",
            "Ground is flat, so the grade is the fall of the invert. Cover is measured at the upstream end.",
            "The 3D model shows the pipe at its mid-length level. The grade is shown in the long section.",
            "Manholes sit at both ends and at no more than 100 m spacing. Pipe, manhole and bedding rates are indicative.",
        ]),
        "detention_pond" => list.extend([
            "Storage is excess peak flow × storm duration, with runoff coefficients of 0.3 pervious and 0.9 impervious (rational method). This is not a hydrograph model.",
            "The pond is in-ground and square on plan, with 1 in 3 batters. The outlet chamber allows 1.5 m³ of concrete. Infiltration, sediment and water quality are not modelled.",
            "The 3D model extrudes the pond's section across its width, so the pond ends are square.",
        ]),
        "bridge_span" => list.extend([
            "Solid reinforced concrete slab, simply supported, analysed as a strip one metre wide. Lane distribution and the effect of the deck width are not modelled.",
            "Reinforcement is 0.5% of the section with 80 mm cover. Capacity uses a simplified stress block, not AS 5100.5 in full.",
            "Super-imposed dead load is 2 kPa. Live load is one input, not the AS 5100.2 traffic or pedestrian models. Spans above about 25 m need girders, which are not modelled.",
            "Abutments are simple stems on footings, with bearings at 1.5 m above ground. Piers, bearings, joints, scour, hydraulics and foundations are not designed.",
        ]),
        "culvert_pipe" => list.extend([
            "Capacity is full-bore Manning flow (n = 0.013) for the standard bore. Inlet and outlet control, headwater, tailwater and scour are not modelled.",
            "Embankment is shown as a single fill block over the pipe, with the cover measured to the crest. Headwalls are 2.0 m wide, 1.0 m high and 0.25 m thick.",
            "Pipe, bedding and headwall rates are indicative, not quotes.",
        ]),
        "pump_station" => list.extend([
            "Wet well volume is Q × T / 4 for one on/off duty pump at twice the inflow, with the cycle time set per alternative. Pump selection, head, pipework and valves are not designed.",
            "Walls are 0.3 m thick on a 0.4 m base, with about 110 kg/m³ of reinforcement. Excavation has 0.8 m of working room. Pumps, controls and electrical are not priced.",
            "The 3D model extrudes the well section across its width, so the well is shown as a block, not a cylinder.",
        ]),
        "swale" => list.extend([
            "Peak flow is the rational method with C = 0.3 pervious and 0.9 impervious, at one design intensity. Real rainfall data (HIRDS or ARR) is not used yet.",
            "Swale is trapezoidal with a 0.5 m base and 1:3 side slopes, sized for the design velocity. The 0.5 m/s check is a vegetation guideline, not a hydraulic design.",
            "The rain garden adds 0.5 m of filter media at the base. Infiltration is taken as 0.2 m/h. Water quality and sediment are not modelled.",
            "Embodied carbon counts only the filter media. Earthworks and turf have no emission factor here, so a grass swale shows zero carbon.",
        ]),
        "carpark" => list.extend([
            "Bays are double-loaded either side of one aisle, so the stall count rounds up to an even number of rows. Ramps, accessible bays and landscaping are not laid out.",
            "Pavement layers follow the road rule for the subgrade CBR, with asphalt set by traffic category. A weak subgrade (CBR below 3) needs a geotechnical design.",
            "Drainage, kerbs and line marking are not designed or priced. Rates are indicative, not quotes.",
        ]),
        _ => {}
    }
    list
}

// ---------------------------------------------------------------------------
// Bridge span (solid slab)
// ---------------------------------------------------------------------------

const BRIDGE_SUPER_DEAD_KPA: f64 = 2.0; // surfacing, barriers and services
const BRIDGE_STEEL_RATIO: f64 = 0.005; // tension steel as a fraction of the section
const BRIDGE_FY: f64 = 500.0; // MPa
const BRIDGE_FC: f64 = 25.0; // MPa
const BRIDGE_COVER: f64 = 0.08; // m to the tension steel
const BRIDGE_PHI_BENDING: f64 = 0.8;
const BRIDGE_PHI_SHEAR: f64 = 0.7;
const BRIDGE_REBAR_KG_M3: f64 = 130.0;
const BRIDGE_BEARING_LEVEL: f64 = 1.5; // m above ground to the underside of the deck
const ABUTMENT_HALF_WIDTH: f64 = 0.6;
const ABUTMENT_FOOTING_DEPTH: f64 = 0.6; // below ground

/// A simply supported solid slab bridge, analysed as a strip one metre wide. This is a preliminary
/// size for comparing options. Spans above about 25 m are better served by girders, which are not
/// modelled, so the compliance rules warn beyond that.
fn bridge_alternatives(p: &Value) -> Result<Vec<Built>, String> {
    let span = number(p, "span", 20.0, 6.0, 60.0, "Span")?;
    let width = number(p, "deck_width", 8.0, 3.0, 15.0, "Deck width")?;
    let live = number(p, "live_load_kpa", 5.0, 1.0, 20.0, "Live load")?;

    // Depth as span over a ratio. Economy is the thinnest slab that still just works at 20 m.
    let variants: [(&str, &str, f64); 3] = [
        ("Economy", "economy", 17.0),
        ("Balanced", "balanced", 15.0),
        ("Robust", "robust", 13.0),
    ];

    Ok(variants
        .into_iter()
        .map(|(name, variant, ratio)| {
            let depth = round_up(span / ratio, 0.05);
            let d_eff = depth - BRIDGE_COVER;
            // One abutment, per metre of width: a stem up to bearing level, and a footing below ground.
            let abutment_m3 = width
                * (2.0 * ABUTMENT_HALF_WIDTH * BRIDGE_BEARING_LEVEL
                    + 2.0 * ABUTMENT_HALF_WIDTH * ABUTMENT_FOOTING_DEPTH);

            // Ultimate actions per metre of width: 1.25 dead, 1.5 live.
            let w_u = 1.25 * (CONCRETE_UNIT_WEIGHT * depth + BRIDGE_SUPER_DEAD_KPA) + 1.5 * live;
            let m_star = w_u * span * span / 8.0;
            let v_star = w_u * span / 2.0;

            // Simplified flexural and shear capacity per metre of width (kN·m and kN).
            let rho_term = 1.0 - 0.6 * BRIDGE_STEEL_RATIO * BRIDGE_FY / BRIDGE_FC;
            let m_cap = BRIDGE_PHI_BENDING * BRIDGE_STEEL_RATIO * BRIDGE_FY * d_eff * d_eff * rho_term * 1000.0;
            let v_cap = BRIDGE_PHI_SHEAR * 0.17 * BRIDGE_FC.sqrt() * d_eff * 1000.0;
            let margin = m_cap / m_star;
            let shear_ratio = v_star / v_cap;

            let concrete_m3 = span * width * depth + 2.0 * abutment_m3;
            let quantities = Quantities {
                concrete_m3,
                rebar_kg: concrete_m3 * BRIDGE_REBAR_KG_M3,
                formwork_m2: span * width + 2.0 * span * depth,
                excavation_m3: (span + 3.0) * (width + 2.0) * 1.5,
                ..Quantities::default()
            };

            let top = BRIDGE_BEARING_LEVEL + depth;
            let section2d = vec![
                polygon(&rect(-3.0, -1.0, span + 3.0, 0.0), "soil", "Ground"),
                line([-3.0, 0.0], [span + 3.0, 0.0], "ground"),
                polygon(&rect(-ABUTMENT_HALF_WIDTH, -ABUTMENT_FOOTING_DEPTH, ABUTMENT_HALF_WIDTH, BRIDGE_BEARING_LEVEL), "concrete", "Abutment"),
                polygon(
                    &rect(span - ABUTMENT_HALF_WIDTH, -ABUTMENT_FOOTING_DEPTH, span + ABUTMENT_HALF_WIDTH, BRIDGE_BEARING_LEVEL),
                    "concrete",
                    "Abutment",
                ),
                polygon(&rect(0.0, BRIDGE_BEARING_LEVEL, span, top), "concrete", "Deck slab"),
                dimension([0.0, top + 0.8], [span, top + 0.8], &format!("{} span", metres(span)), 0.0),
                dimension([-1.2, BRIDGE_BEARING_LEVEL], [-1.2, top], &format!("{} deep", metres(depth)), 0.0),
                label([span / 2.0, top + 1.6], &format!("Live load {live:.1} kPa")),
            ];
            let plan2d = vec![
                polygon(&rect(0.0, 0.0, width, span), "concrete", "Deck slab"),
                polygon(&rect(0.0, -1.2, width, 0.0), "concrete", "Abutment"),
                polygon(&rect(0.0, span, width, span + 1.2), "concrete", "Abutment"),
                dimension([0.0, -1.5], [width, -1.5], &format!("{} wide", metres(width)), 0.0),
                dimension([width + 0.5, 0.0], [width + 0.5, span], &format!("{} span", metres(span)), 0.0),
            ];
            let model3d = vec![
                prism_at(&rect(-3.0, -1.0, span + 3.0, 0.0), -2.0, width + 4.0, "soil", "Ground", 0.25),
                prism(&rect(0.0, BRIDGE_BEARING_LEVEL, span, top), width, "concrete", "Deck slab", 1.0),
                prism(
                    &rect(-ABUTMENT_HALF_WIDTH, -ABUTMENT_FOOTING_DEPTH, ABUTMENT_HALF_WIDTH, BRIDGE_BEARING_LEVEL),
                    width,
                    "concrete",
                    "Abutment",
                    1.0,
                ),
                prism(
                    &rect(span - ABUTMENT_HALF_WIDTH, -ABUTMENT_FOOTING_DEPTH, span + ABUTMENT_HALF_WIDTH, BRIDGE_BEARING_LEVEL),
                    width,
                    "concrete",
                    "Abutment",
                    1.0,
                ),
            ];

            Built {
                name,
                variant,
                params: json!({
                    "span": span, "deck_width": width, "live_load_kpa": live,
                    "depth": round_to(depth, 3),
                }),
                compliance_params: json!({
                    "span": span, "depth": depth, "deck_width": width,
                    "moment_margin": round_to(margin, 3), "shear_ratio": round_to(shear_ratio, 3),
                }),
                section2d,
                plan2d,
                model3d,
                quantities,
                analysis: json!({
                    "method": "Simply supported solid slab, strip per metre of width. ULS 1.25 dead + 1.5 live",
                    "design_moment_knm_per_m": round_to(m_star, 1),
                    "moment_capacity_knm_per_m": round_to(m_cap, 1),
                    "design_shear_kn_per_m": round_to(v_star, 1),
                    "shear_capacity_kn_per_m": round_to(v_cap, 1),
                    "reinforcement_ratio_pct": BRIDGE_STEEL_RATIO * 100.0,
                }),
                margin: Some(margin),
                extra_checks: Vec::new(),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alt(result: &Value, i: usize) -> &Value {
        &result["alternatives"][i]
    }

    #[test]
    fn polygon_area_of_a_rectangle() {
        assert!((area(&rect(0.0, 0.0, 2.0, 3.0)) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn round_up_keeps_exact_multiples() {
        assert!((round_up(0.9, 0.05) - 0.9).abs() < 1e-9);
        assert!((round_up(0.91, 0.05) - 0.95).abs() < 1e-9);
    }

    #[test]
    fn wall_gives_three_alternatives_with_growing_stability() {
        let r = generate("retaining_wall", &json!({"height": 3.0})).unwrap();
        let ot: Vec<f64> = (0..3)
            .map(|i| {
                alt(&r, i)["analysis"]["overturning_factor"]
                    .as_f64()
                    .unwrap()
            })
            .collect();
        assert!(ot[0] < ot[1] && ot[1] < ot[2], "overturning factors {ot:?}");
        let cost: Vec<f64> = (0..3)
            .map(|i| alt(&r, i)["cost_estimate"].as_f64().unwrap())
            .collect();
        assert!(
            cost[0] < cost[2],
            "robust costs more than economy: {cost:?}"
        );
    }

    #[test]
    fn exactly_one_alternative_is_recommended_when_one_passes() {
        let r = generate("retaining_wall", &json!({"height": 3.0})).unwrap();
        assert_eq!(r["no_compliant_alternative"], false);
        let n = r["alternatives"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["recommended"] == true)
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn wall_quantity_matches_geometry() {
        let r = generate("retaining_wall", &json!({"height": 3.0, "length": 10.0})).unwrap();
        let a = alt(&r, 1);
        // The concrete polygon in the section times the length is the concrete quantity.
        let concrete = a["geometry"]["section2d"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"] == "Concrete wall")
            .unwrap();
        let pts: Vec<Pt> = concrete["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
            .collect();
        let expected = area(&pts) * 10.0;
        let got = a["quantities"]["concrete_m3"].as_f64().unwrap();
        assert!((got - expected).abs() < 0.01, "{got} vs {expected}");
    }

    #[test]
    fn nothing_is_recommended_when_every_alternative_fails() {
        // A tall wall on clay slides at every size: the result must say so, not pick a winner.
        let r = generate(
            "retaining_wall",
            &json!({"height": 6.0, "soil_type": "clay"}),
        )
        .unwrap();
        let alts = r["alternatives"].as_array().unwrap();
        assert!(alts.iter().all(|a| a["compliance"]["overall"] == "fail"));
        assert!(alts.iter().all(|a| a["recommended"] == false));
        assert_eq!(r["no_compliant_alternative"], true);
    }

    #[test]
    fn a_recommended_alternative_never_fails_a_check() {
        for h in [1.0, 2.0, 3.0, 4.0, 5.0] {
            let r = generate("retaining_wall", &json!({"height": h})).unwrap();
            for a in r["alternatives"].as_array().unwrap() {
                if a["recommended"] == true {
                    assert_ne!(a["compliance"]["overall"], "fail", "height {h}");
                }
            }
        }
    }

    #[test]
    fn sign_off_is_a_warning_not_a_failure() {
        let r = generate("retaining_wall", &json!({"height": 3.0})).unwrap();
        let results = alt(&r, 2)["compliance"]["results"].as_array().unwrap();
        let signoff = results.iter().find(|c| c["code"] == "AS4678-EN1").unwrap();
        assert_eq!(signoff["severity"], "warning");
    }

    #[test]
    fn gabion_wall_has_no_concrete() {
        let r = generate(
            "retaining_wall",
            &json!({"height": 2.0, "material": "gabion"}),
        )
        .unwrap();
        assert_eq!(
            alt(&r, 0)["quantities"]["concrete_m3"].as_f64().unwrap(),
            0.0
        );
        assert!(alt(&r, 0)["quantities"]["gabion_fill_m3"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn unsupported_wall_types_are_refused_not_faked() {
        let err = generate("retaining_wall", &json!({"material": "bamboo"})).unwrap_err();
        assert!(err.contains("engineer"));
    }

    #[test]
    fn foundation_width_meets_bearing_in_every_alternative() {
        let r = generate(
            "strip_foundation",
            &json!({"load_kn_per_m": 150.0, "bearing_capacity_kpa": 100.0}),
        )
        .unwrap();
        for i in 0..3 {
            let a = alt(&r, i);
            let w = a["parameters"]["width"].as_f64().unwrap();
            assert!(150.0 / w <= 100.0 + 1e-6, "width {w} is too narrow");
            assert_eq!(
                a["compliance"]["overall"], "pass",
                "alt {i}: {}",
                a["compliance"]
            );
        }
    }

    #[test]
    fn culvert_concrete_excludes_the_opening() {
        let r = generate(
            "box_culvert",
            &json!({"span": 2.0, "height": 1.5, "cover": 1.0, "length": 10.0}),
        )
        .unwrap();
        let a = alt(&r, 1);
        let t = a["parameters"]["member_thickness"].as_f64().unwrap();
        let expected = ((2.0 + 2.0 * t) * (1.5 + 2.0 * t) - 2.0 * 1.5) * 10.0;
        let got = a["quantities"]["concrete_m3"].as_f64().unwrap();
        assert!((got - expected).abs() < 0.01, "{got} vs {expected}");
        assert!(
            a["structural_rating"].is_null(),
            "no analysis means no rating"
        );
    }

    #[test]
    fn out_of_range_parameters_are_rejected() {
        assert!(generate("retaining_wall", &json!({"height": 50.0})).is_err());
        assert!(generate("strip_foundation", &json!({"load_kn_per_m": "abc"})).is_err());
        assert!(generate("box_culvert", &json!({"span": -1.0})).is_err());
        assert!(generate("bridge", &json!({})).is_err());
    }

    #[test]
    fn every_template_in_the_form_list_can_be_generated_with_defaults() {
        for t in templates().as_array().unwrap() {
            let id = t["id"].as_str().unwrap();
            let mut params = serde_json::Map::new();
            for p in t["parameters"].as_array().unwrap() {
                params.insert(p["id"].as_str().unwrap().to_string(), p["value"].clone());
            }
            generate(id, &Value::Object(params)).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
    }

    #[test]
    fn json_has_no_nulls_from_non_finite_numbers() {
        let r = generate(
            "retaining_wall",
            &json!({"height": 12.0, "soil_type": "clay", "water_table": true}),
        )
        .unwrap();
        for a in r["alternatives"].as_array().unwrap() {
            assert!(a["analysis"]["max_bearing_kpa"].is_number());
            assert!(a["analysis"]["overturning_factor"].is_number());
        }
    }
}

#[cfg(test)]
mod rating_tests {
    use super::*;

    #[test]
    fn structural_rating_fits_the_designs_api_scale() {
        for h in [1.0, 3.0, 6.0, 12.0] {
            let r = generate("retaining_wall", &json!({"height": h})).unwrap();
            for a in r["alternatives"].as_array().unwrap() {
                let rating = a["structural_rating"].as_i64().unwrap();
                assert!((1..=10).contains(&rating), "height {h}: rating {rating}");
            }
        }
        let f = generate("strip_foundation", &json!({})).unwrap();
        for a in f["alternatives"].as_array().unwrap() {
            assert!((1..=10).contains(&a["structural_rating"].as_i64().unwrap()));
        }
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    #[test]
    fn coordinates_have_no_floating_point_noise() {
        let r = generate("retaining_wall", &json!({"height": 3.0})).unwrap();
        let text = serde_json::to_string(&r["alternatives"][0]["geometry"]).unwrap();
        // Any run of nine or more digits after a decimal point is noise, e.g. 1.6500000000000001.
        let noisy = text
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .any(|tok| tok.split_once('.').is_some_and(|(_, frac)| frac.len() > 4));
        assert!(!noisy, "geometry has unrounded numbers: {text}");
    }
}

#[cfg(test)]
mod infrastructure_tests {
    use super::*;

    fn alt(result: &Value, i: usize) -> &Value {
        &result["alternatives"][i]
    }

    #[test]
    fn pipe_is_sized_to_run_at_most_80_percent_full() {
        // 150 L/s at 1% needs DN450. DN375 carries only 140 L/s at 80% full, DN450 carries 228 L/s.
        let r = generate(
            "stormwater_pipe",
            &json!({"design_flow_l_s": 150.0, "slope_percent": 1.0}),
        )
        .unwrap();
        assert_eq!(alt(&r, 0)["parameters"]["bore_mm"], 450);
        for a in r["alternatives"].as_array().unwrap() {
            let pct = a["analysis"]["design_flow_percent_full"].as_f64().unwrap();
            assert!(pct <= 80.0 + 1e-6, "{pct}");
        }
    }

    #[test]
    fn larger_flow_gives_a_larger_pipe() {
        let small = generate("stormwater_pipe", &json!({"design_flow_l_s": 50.0})).unwrap();
        let big = generate("stormwater_pipe", &json!({"design_flow_l_s": 400.0})).unwrap();
        let bore = |r: &Value| alt(r, 0)["parameters"]["bore_mm"].as_i64().unwrap();
        assert!(bore(&big) > bore(&small));
    }

    #[test]
    fn manholes_are_at_most_100_m_apart_including_both_ends() {
        // 250 m: ceil(2.5) + 1 = 4 manholes, 83 m apart.
        let r = generate("stormwater_pipe", &json!({"length": 250.0})).unwrap();
        assert_eq!(alt(&r, 0)["quantities"]["manholes"], 4);
    }

    #[test]
    fn a_flow_no_pipe_can_carry_is_refused() {
        let err = generate(
            "stormwater_pipe",
            &json!({"design_flow_l_s": 5000.0, "slope_percent": 0.1}),
        )
        .unwrap_err();
        assert!(err.contains("No standard pipe size"), "{err}");
    }

    #[test]
    fn pond_storage_meets_the_required_volume_in_every_alternative() {
        let r = generate("detention_pond", &json!({})).unwrap();
        for a in r["alternatives"].as_array().unwrap() {
            let provided = a["analysis"]["storage_provided_m3"].as_f64().unwrap();
            let required = a["analysis"]["required_storage_m3"].as_f64().unwrap();
            assert!(
                provided >= required - 1e-3,
                "provided {provided} required {required}"
            );
        }
    }

    #[test]
    fn pond_sides_are_one_in_three() {
        let r = generate("detention_pond", &json!({})).unwrap();
        let p = &alt(&r, 0)["parameters"];
        let depth = p["depth"].as_f64().unwrap();
        let base = p["base_m"].as_f64().unwrap();
        let top = p["top_m"].as_f64().unwrap();
        assert!(
            ((top - base) / 2.0 - 3.0 * depth).abs() < 0.02,
            "top {top} base {base} depth {depth}"
        );
    }

    #[test]
    fn no_detention_is_refused_when_runoff_does_not_increase() {
        let err = generate(
            "detention_pond",
            &json!({"impervious_pct": 0.0, "pre_development_c": 0.5}),
        )
        .unwrap_err();
        assert!(err.contains("no detention is needed"), "{err}");
    }

    #[test]
    fn weaker_subgrade_needs_thicker_pavement() {
        let depth = |cbr: f64| {
            let r = generate("road_cross_section", &json!({"subgrade_cbr": cbr})).unwrap();
            alt(&r, 0)["analysis"]["pavement_depth_m"].as_f64().unwrap()
        };
        assert!(depth(2.0) > depth(15.0));
    }

    #[test]
    fn asphalt_quantity_matches_carriageway_area() {
        // Economy surfacing is 40 mm: 7 m × 0.04 m × 100 m = 28 m³.
        let r = generate(
            "road_cross_section",
            &json!({"carriageway_width": 7.0, "length": 100.0}),
        )
        .unwrap();
        assert_eq!(
            alt(&r, 0)["quantities"]["asphalt_m3"].as_f64().unwrap(),
            28.0
        );
    }

    #[test]
    fn narrow_lanes_fail_the_lane_width_rule() {
        let r = generate(
            "road_cross_section",
            &json!({"carriageway_width": 5.0, "lanes": 2.0}),
        )
        .unwrap();
        let rules = alt(&r, 0)["compliance"]["results"].as_array().unwrap();
        let lane = rules.iter().find(|c| c["code"] == "RD-L1").unwrap();
        assert_eq!(lane["severity"], "fail");
    }
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    fn margins(r: &Value) -> Vec<f64> {
        r["alternatives"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                a["compliance"]["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["code"] == "AS5100-M1")
                    .unwrap()["value"]
                    .as_f64()
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn default_span_gives_a_recommended_bridge_that_meets_capacity() {
        let r = generate("bridge_span", &json!({})).unwrap();
        assert_eq!(r["no_compliant_alternative"], json!(false));
        assert!(margins(&r).iter().all(|m| *m >= 1.0), "{:?}", margins(&r));
    }

    #[test]
    fn deeper_slabs_have_more_moment_capacity() {
        let r = generate("bridge_span", &json!({"span": 18})).unwrap();
        let m = margins(&r);
        assert!(m[0] < m[1] && m[1] < m[2], "{m:?}");
    }

    #[test]
    fn very_long_solid_slab_is_refused_as_not_compliant() {
        let r = generate("bridge_span", &json!({"span": 60})).unwrap();
        assert_eq!(r["no_compliant_alternative"], json!(true));
    }

    #[test]
    fn bridge_quantities_match_the_geometry_depth() {
        let r = generate("bridge_span", &json!({"span": 20, "deck_width": 8})).unwrap();
        let alt = &r["alternatives"][1];
        let depth = alt["parameters"]["depth"].as_f64().unwrap();
        let conc = alt["quantities"]["concrete_m3"].as_f64().unwrap();
        let deck = 20.0 * 8.0 * depth;
        assert!(
            conc > deck,
            "concrete {conc} should include the deck {deck} and abutments"
        );
    }
}

#[cfg(test)]
mod extra_design_tests {
    use super::*;

    fn alt(result: &Value, i: usize) -> &Value {
        &result["alternatives"][i]
    }

    #[test]
    fn culvert_bore_grows_with_the_flow_and_each_option_carries_its_flow() {
        let small = generate("culvert_pipe", &json!({"design_flow_m3s": 0.5})).unwrap();
        let big = generate("culvert_pipe", &json!({"design_flow_m3s": 6.0})).unwrap();
        let bore = |r: &Value, i: usize| alt(r, i)["parameters"]["diameter_mm"].as_u64().unwrap();
        assert!(bore(&big, 0) > bore(&small, 0));
        // Options rise in size: economy ≤ balanced ≤ robust.
        assert!(bore(&small, 0) <= bore(&small, 1) && bore(&small, 1) <= bore(&small, 2));
        for i in 0..3 {
            let margin = alt(&small, i)["compliance"]["results"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["code"] == "CULV-CAP")
                .unwrap()["severity"]
                .clone();
            assert_eq!(margin, "pass", "option {i}");
        }
    }

    #[test]
    fn culvert_flow_beyond_the_largest_bore_fails_capacity() {
        let r = generate("culvert_pipe", &json!({"design_flow_m3s": 40.0})).unwrap();
        assert_eq!(r["no_compliant_alternative"], true);
    }

    #[test]
    fn culvert_pipe_quantities_follow_the_geometry() {
        let r = generate("culvert_pipe", &json!({"length": 30.0})).unwrap();
        assert_eq!(alt(&r, 0)["quantities"]["pipe_m"], 30.0);
        assert!(
            alt(&r, 0)["quantities"]["drainage_aggregate_m3"]
                .as_f64()
                .unwrap()
                > 0.0
        );
    }

    #[test]
    fn pump_wet_well_meets_its_cycle_time_and_the_start_limit() {
        let r = generate("pump_station", &json!({"inflow_l_s": 10.0})).unwrap();
        // Economy is designed for a 10 min cycle, so it starts 6 times an hour at most.
        let starts = alt(&r, 0)["analysis"]["starts_per_hour"].as_f64().unwrap();
        assert!(starts <= 6.0 + 1e-9, "{starts}");
        let cycle = alt(&r, 0)["analysis"]["actual_cycle_min"].as_f64().unwrap();
        assert!(cycle >= 10.0 - 1e-9, "{cycle}");
    }

    #[test]
    fn pump_well_depth_must_cover_the_active_depth() {
        assert!(
            generate(
                "pump_station",
                &json!({"active_depth_m": 3.0, "well_depth_m": 3.2})
            )
            .is_err()
        );
    }

    #[test]
    fn swale_stays_under_the_vegetation_velocity_and_only_the_robust_option_has_media() {
        let r = generate("swale", &json!({})).unwrap();
        for i in 0..3 {
            let v = alt(&r, i)["compliance"]["results"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["code"] == "SW-V")
                .unwrap()["severity"]
                .clone();
            assert_eq!(v, "pass", "option {i}");
        }
        assert_eq!(alt(&r, 0)["quantities"]["drainage_aggregate_m3"], 0.0);
        assert!(
            alt(&r, 2)["quantities"]["drainage_aggregate_m3"]
                .as_f64()
                .unwrap()
                > 0.0
        );
    }

    #[test]
    fn carpark_provides_the_bays_asked_for_and_thicker_asphalt_costs_more() {
        let r = generate("carpark", &json!({"bays": 25.0})).unwrap();
        let stalls = alt(&r, 0)["compliance"]["results"]
            .as_array()
            .unwrap()
            .len();
        assert_eq!(stalls, 4);
        let asphalt = |i: usize| alt(&r, i)["quantities"]["asphalt_m3"].as_f64().unwrap();
        assert!(asphalt(0) < asphalt(1) && asphalt(1) < asphalt(2));
        assert!(alt(&r, 0)["analysis"]["stalls_provided"].as_f64().unwrap() >= 25.0);
    }

    #[test]
    fn weak_subgrade_fails_the_carpark_check() {
        let r = generate("carpark", &json!({"subgrade_cbr": 2.0})).unwrap();
        let cbr = alt(&r, 1)["compliance"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["code"] == "CP-CBR")
            .unwrap()["severity"]
            .clone();
        assert_eq!(cbr, "fail");
    }
}

#[cfg(test)]
mod block_wall_tests {
    use super::*;

    #[test]
    fn block_walls_are_quantified_as_concrete_not_gabion() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "block", "height": 2.0}),
        )
        .unwrap();
        let alts = r["alternatives"].as_array().unwrap();
        assert_eq!(alts.len(), 3);
        for alt in alts {
            assert!(alt["quantities"]["concrete_m3"].as_f64().unwrap() > 0.0);
            assert_eq!(alt["quantities"]["gabion_fill_m3"], 0.0);
            assert_eq!(alt["parameters"]["material"], "block");
        }
    }

    #[test]
    fn heavier_block_units_give_a_larger_overturning_ratio_than_gabion() {
        let overturning = |material: &str| {
            let r = generate(
                "retaining_wall",
                &json!({"material": material, "height": 2.0}),
            )
            .unwrap();
            let check = r["alternatives"][1]["compliance"]["results"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["code"] == "AS4678-OT1")
                .unwrap()
                .clone();
            check["value"].as_f64().unwrap()
        };
        // Same geometry, so the 21 kN/m³ blocks resist overturning better than 17 kN/m³ gabion.
        assert!(overturning("block") > overturning("gabion"));
    }

    #[test]
    fn stone_walls_have_no_gabion_and_are_quantified_as_concrete() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "stone", "height": 2.0}),
        )
        .unwrap();
        for alt in r["alternatives"].as_array().unwrap() {
            assert_eq!(alt["parameters"]["material"], "stone");
            assert!(alt["quantities"]["concrete_m3"].as_f64().unwrap() > 0.0);
            assert_eq!(alt["quantities"]["gabion_fill_m3"], 0.0);
        }
    }

    #[test]
    fn crib_walls_are_priced_as_granular_fill() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "crib", "height": 2.0}),
        )
        .unwrap();
        for alt in r["alternatives"].as_array().unwrap() {
            assert_eq!(alt["parameters"]["material"], "crib");
            assert!(alt["quantities"]["drainage_aggregate_m3"].as_f64().unwrap() > 0.0);
            assert_eq!(alt["quantities"]["concrete_m3"], 0.0);
        }
    }

    #[test]
    fn unknown_wall_materials_are_still_refused() {
        assert!(generate("retaining_wall", &json!({"material": "bamboo"})).is_err());
    }
}

#[cfg(test)]
mod cantilever_tests {
    use super::*;

    #[test]
    fn embedment_grows_with_height_and_is_finite_for_every_soil() {
        for kind in ["granular", "clay", "silt", "rock"] {
            let soil = soil(kind).unwrap();
            let short = cantilever_embedment(1.5, &soil, 5.0, 2.0);
            let tall = cantilever_embedment(3.0, &soil, 5.0, 2.0);
            assert!(short.is_finite() && short > 0.0, "{kind}");
            assert!(tall > short, "{kind}");
        }
    }

    #[test]
    fn a_higher_passive_factor_needs_more_embedment() {
        let soil = soil("granular").unwrap();
        assert!(
            cantilever_embedment(2.5, &soil, 5.0, 2.5) > cantilever_embedment(2.5, &soil, 5.0, 1.5)
        );
    }

    #[test]
    fn timber_economy_option_meets_its_bending_check_at_a_modest_height() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "timber", "height": 2.0}),
        )
        .unwrap();
        let margin = r["alternatives"][0]["analysis"]["bending_margin"]
            .as_f64()
            .unwrap();
        assert!(margin >= 1.0, "{margin}");
    }

    #[test]
    fn sheet_pile_sections_grow_with_the_retained_height() {
        let section = |h: f64| {
            let r = generate(
                "retaining_wall",
                &json!({"material": "sheet_pile", "height": h}),
            )
            .unwrap();
            r["alternatives"][0]["parameters"]["section"]["section_modulus_cm3_per_m"]
                .as_f64()
                .unwrap()
        };
        assert!(section(4.0) >= section(1.5));
    }
}

#[cfg(test)]
mod generic_wall_tests {
    use super::*;

    fn check(alt: &Value, code: &str) -> Value {
        alt["compliance"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["code"] == code)
            .unwrap_or_else(|| panic!("missing {code}"))
            .clone()
    }

    #[test]
    fn vinyl_walls_are_quantified_as_vinyl_face_area() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "vinyl", "height": 2.0}),
        )
        .unwrap();
        for alt in r["alternatives"].as_array().unwrap() {
            assert!(alt["quantities"]["vinyl_m2"].as_f64().unwrap() > 0.0);
            assert_eq!(alt["quantities"]["sheet_steel_kg"], 0.0);
        }
    }

    #[test]
    fn soldier_pile_walls_carry_steel_piles_and_timber_lagging() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "soldier_pile", "height": 3.0}),
        )
        .unwrap();
        let alt = &r["alternatives"][0];
        assert!(alt["quantities"]["sheet_steel_kg"].as_f64().unwrap() > 0.0);
        assert!(alt["quantities"]["timber_m3"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn mse_walls_report_geogrid_and_overall_stability() {
        let r = generate("retaining_wall", &json!({"material": "mse", "height": 4.0})).unwrap();
        let alt = &r["alternatives"][1];
        assert!(alt["quantities"]["geogrid_m2"].as_f64().unwrap() > 0.0);
        assert!(alt["analysis"]["overturning_ratio"].as_f64().unwrap() > 0.0);
        assert!(check(alt, "MSE-G1")["value"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn soil_nail_walls_report_nail_capacity() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "soil_nail", "height": 5.0}),
        )
        .unwrap();
        for alt in r["alternatives"].as_array().unwrap() {
            assert!(check(alt, "NAIL-C1")["value"].as_f64().unwrap() > 0.0);
            assert!(alt["quantities"]["sheet_steel_kg"].as_f64().unwrap() > 0.0);
        }
    }

    #[test]
    fn counterfort_walls_check_their_members() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "counterfort", "height": 6.0}),
        )
        .unwrap();
        for alt in r["alternatives"].as_array().unwrap() {
            assert!(check(alt, "CF-M1")["value"].as_f64().unwrap() > 0.0);
            assert!(alt["quantities"]["concrete_m3"].as_f64().unwrap() > 0.0);
        }
    }

    #[test]
    fn anchored_soldier_walls_check_the_pile_and_the_anchor() {
        let r = generate(
            "retaining_wall",
            &json!({"material": "soldier_anchored", "height": 4.0}),
        )
        .unwrap();
        for alt in r["alternatives"].as_array().unwrap() {
            assert!(check(alt, "ANC-P1")["value"].as_f64().unwrap() > 0.0);
            assert!(check(alt, "ANC-A1")["value"].as_f64().unwrap() > 0.0);
            let anchor = alt["parameters"]["anchor_depth_m"].as_f64().unwrap();
            assert!((anchor - 4.0 / 3.0).abs() < 0.01, "{anchor}");
        }
    }
}
