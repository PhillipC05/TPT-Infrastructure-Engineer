use serde_json::{Value, json};

use crate::util::{round_to, value_to_f64};

struct Check {
    code: &'static str,
    name: &'static str,
    standard: &'static str,
    severity: &'static str,
    message: String,
    value: Value,
    limit: Value,
}

impl Check {
    fn to_json(&self) -> Value {
        json!({
            "code": self.code,
            "name": self.name,
            "standard": self.standard,
            "severity": self.severity,
            "message": self.message,
            "value": self.value,
            "limit": self.limit,
        })
    }
}

fn num(params: &Value, key: &str, default: f64) -> f64 {
    value_to_f64(params.get(key)).unwrap_or(default)
}

fn flag(params: &Value, key: &str, default: bool) -> bool {
    params.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn pass_fail(ok: bool) -> &'static str {
    if ok { "pass" } else { "fail" }
}

fn pass_warning(ok: bool) -> &'static str {
    if ok { "pass" } else { "warning" }
}

pub fn check(design_type: &str, params: &Value) -> Value {
    let results = match design_type {
        "retaining_wall" => check_retaining_wall(params),
        "strip_foundation" => check_strip_foundation(params),
        "box_culvert" => check_box_culvert(params),
        "stormwater_pipe" => check_stormwater_pipe(params),
        "road_cross_section" => check_road_cross_section(params),
        "detention_pond" => check_detention_pond(params),
        "bridge_span" => check_bridge_span(params),
        "culvert_pipe" => check_culvert_pipe(params),
        "pump_station" => check_pump_station(params),
        "swale" => check_swale(params),
        "carpark" => check_carpark(params),
        _ => {
            return json!({"error": format!("No compliance rules for design type '{design_type}'")});
        }
    };

    let passed = results.iter().filter(|r| r.severity == "pass").count();
    let warnings = results.iter().filter(|r| r.severity == "warning").count();
    let failures = results.iter().filter(|r| r.severity == "fail").count();
    let score = if results.is_empty() {
        0
    } else {
        (100.0 * passed as f64 / results.len() as f64).round() as i64
    };

    json!({
        "design_type": design_type,
        "total_checks": results.len(),
        "passed": passed,
        "warnings": warnings,
        "failures": failures,
        "compliance_score": score,
        "overall": if failures > 0 { "fail" } else if warnings > 0 { "warning" } else { "pass" },
        "results": results.iter().map(Check::to_json).collect::<Vec<_>>(),
    })
}

fn check_retaining_wall(p: &Value) -> Vec<Check> {
    let height = num(p, "height", 0.0);
    let embedment = num(p, "embedment_depth", height * 0.3);
    let has_drainage = flag(p, "drainage_layer", true);
    let surcharge = num(p, "surcharge_kpa", 5.0);
    let ot_ratio = num(p, "overturning_ratio", 1.5);
    let slide_ratio = num(p, "sliding_ratio", 1.5);
    let engineer_reviewed = flag(p, "engineer_reviewed", height <= 1.5);

    let required = height * 0.3;
    vec![
        Check {
            code: "AS4678-E1",
            name: "Embedment depth",
            standard: "AS 4678-2002 §4.3",
            severity: pass_fail(embedment >= required),
            message: format!(
                "Embedment {embedment:.2} m {} required {required:.2} m (30% of height)",
                if embedment >= required { "≥" } else { "<" }
            ),
            value: json!(round_to(embedment, 2)),
            limit: json!(round_to(required, 2)),
        },
        Check {
            code: "AS4678-D1",
            name: "Drainage layer",
            standard: "AS 4678-2002 §5.2",
            severity: pass_fail(has_drainage),
            message: if has_drainage {
                "Drainage layer present".to_string()
            } else {
                "Drainage layer behind wall is mandatory".to_string()
            },
            value: json!(has_drainage),
            limit: json!(true),
        },
        Check {
            code: "AS4678-S1",
            name: "Minimum surcharge",
            standard: "AS 4678-2002 §3.4",
            severity: pass_warning(surcharge >= 5.0),
            message: format!(
                "Surcharge {surcharge} kPa {} 5 kPa residential minimum",
                if surcharge >= 5.0 { "≥" } else { "<" }
            ),
            value: json!(surcharge),
            limit: json!(5.0),
        },
        Check {
            code: "AS4678-OT1",
            name: "Overturning stability",
            standard: "AS 4678-2002 §6.2",
            severity: pass_fail(ot_ratio >= 1.5),
            message: format!(
                "Overturning ratio {ot_ratio:.2} {} 1.5 minimum",
                if ot_ratio >= 1.5 { "≥" } else { "<" }
            ),
            value: json!(ot_ratio),
            limit: json!(1.5),
        },
        Check {
            code: "AS4678-SL1",
            name: "Sliding stability",
            standard: "AS 4678-2002 §6.3",
            severity: pass_fail(slide_ratio >= 1.5),
            message: format!(
                "Sliding ratio {slide_ratio:.2} {} 1.5 minimum",
                if slide_ratio >= 1.5 { "≥" } else { "<" }
            ),
            value: json!(slide_ratio),
            limit: json!(1.5),
        },
        Check {
            code: "AS4678-EN1",
            name: "Engineer sign-off",
            standard: "AS 4678-2002 §1.2",
            severity: if engineer_reviewed {
                "pass"
            } else if height > 1.5 {
                "fail"
            } else {
                "warning"
            },
            message: format!(
                "Walls > 1.5 m must be signed off by a chartered engineer. Height = {height} m."
            ),
            value: json!(engineer_reviewed),
            limit: json!(height <= 1.5),
        },
    ]
}

fn check_strip_foundation(p: &Value) -> Vec<Check> {
    let width = num(p, "width", 0.6);
    let depth = num(p, "depth", 0.8);
    let wall_thickness = num(p, "wall_thickness", 0.2);
    let bearing_capacity = num(p, "bearing_capacity_kpa", 100.0);
    let applied_load = num(p, "load_kn_per_m", 100.0);
    let actual_bearing = if width != 0.0 {
        applied_load / width
    } else {
        0.0
    };

    let min_width = wall_thickness * 3.0;
    vec![
        Check {
            code: "AS2870-W1",
            name: "Minimum footing width",
            standard: "AS 2870-2011 §4.3",
            severity: pass_fail(width >= min_width),
            message: format!(
                "Width {width} m {} 3× wall thickness ({min_width:.2} m)",
                if width >= min_width { "≥" } else { "<" }
            ),
            value: json!(width),
            limit: json!(round_to(min_width, 2)),
        },
        Check {
            code: "AS2870-D1",
            name: "Minimum footing depth",
            standard: "AS 2870-2011 §4.4",
            severity: pass_fail(depth >= 0.3),
            message: format!(
                "Depth {depth} m {} 300 mm minimum",
                if depth >= 0.3 { "≥" } else { "<" }
            ),
            value: json!(depth),
            limit: json!(0.3),
        },
        Check {
            code: "AS2870-B1",
            name: "Bearing capacity",
            standard: "AS 2870-2011 §5.2",
            severity: pass_fail(actual_bearing <= bearing_capacity),
            message: format!(
                "Actual bearing {actual_bearing:.1} kPa {} allowable {bearing_capacity} kPa",
                if actual_bearing <= bearing_capacity {
                    "≤"
                } else {
                    ">"
                }
            ),
            value: json!(round_to(actual_bearing, 1)),
            limit: json!(bearing_capacity),
        },
        Check {
            code: "AS2870-FR1",
            name: "Frost depth (NZ)",
            standard: "NZS 3604:2011 §6.2",
            severity: pass_warning(depth >= 0.45),
            message: format!(
                "Depth {depth} m {} 450 mm frost-free minimum (NZ cold regions)",
                if depth >= 0.45 { "≥" } else { "<" }
            ),
            value: json!(depth),
            limit: json!(0.45),
        },
    ]
}

fn check_box_culvert(p: &Value) -> Vec<Check> {
    let span = num(p, "span", 2.4);
    let height = num(p, "height", 1.8);
    let cover = num(p, "cover", 1.0);
    let headroom = num(p, "headroom_ratio", 0.75);

    vec![
        Check {
            code: "AS1597-C1",
            name: "Minimum cover",
            standard: "AS/NZS 1597.2 §4.2",
            severity: pass_fail(cover >= 0.3),
            message: format!(
                "Fill cover {cover} m {} 300 mm minimum",
                if cover >= 0.3 { "≥" } else { "<" }
            ),
            value: json!(cover),
            limit: json!(0.3),
        },
        Check {
            code: "AS1597-H1",
            name: "Headroom ratio",
            standard: "AS/NZS 1597.2 §6.3",
            severity: pass_warning(headroom <= 0.75),
            message: format!(
                "Design flow occupies {:.0}% of capacity (recommended ≤ 75%)",
                headroom * 100.0
            ),
            value: json!(round_to(headroom, 2)),
            limit: json!(0.75),
        },
        Check {
            code: "AS1597-A1",
            name: "Minimum aperture (maintenance)",
            standard: "AS/NZS 1597.2 §3.1",
            severity: pass_warning(span >= 0.6 && height >= 0.6),
            message: format!(
                "Span {span} m × height {height} m — apertures < 600 mm are not maintainable"
            ),
            value: json!(format!("{span}×{height}")),
            limit: json!("0.6×0.6"),
        },
    ]
}

fn check_stormwater_pipe(p: &Value) -> Vec<Check> {
    let diameter = num(p, "diameter_mm", 300.0);
    let slope = num(p, "slope_percent", 1.0);
    let depth = num(p, "depth_m", 0.6);
    let min_slope = if diameter != 0.0 {
        100.0 / diameter
    } else {
        0.0
    };

    vec![
        Check {
            code: "AS3500-S1",
            name: "Self-cleansing slope",
            standard: "AS/NZS 3500.3 §8.4",
            severity: pass_fail(slope >= min_slope),
            message: format!(
                "Slope {slope:.2}% {} {min_slope:.2}% minimum for DN{}",
                if slope >= min_slope { "≥" } else { "<" },
                diameter as i64
            ),
            value: json!(slope),
            limit: json!(round_to(min_slope, 2)),
        },
        Check {
            code: "AS3500-D1",
            name: "Minimum cover depth",
            standard: "AS/NZS 3500.3 §10.2",
            severity: pass_warning(depth >= 0.45),
            message: format!(
                "Cover depth {depth} m {} 450 mm minimum",
                if depth >= 0.45 { "≥" } else { "<" }
            ),
            value: json!(depth),
            limit: json!(0.45),
        },
        Check {
            code: "AS3500-DI1",
            name: "Minimum pipe diameter",
            standard: "AS/NZS 3500.3 §5.1",
            severity: pass_fail(diameter >= 100.0),
            message: format!(
                "Diameter {} mm {} DN100 minimum",
                diameter as i64,
                if diameter >= 100.0 { "≥" } else { "<" }
            ),
            value: json!(diameter as i64),
            limit: json!(100),
        },
    ]
}

fn check_road_cross_section(p: &Value) -> Vec<Check> {
    let lanes = num(p, "lanes", 2.0).max(1.0);
    let lane_width = num(p, "carriageway_width", 7.0) / lanes;
    let footpath = num(p, "footpath_width", 0.0);
    let cbr = num(p, "subgrade_cbr", 5.0);

    vec![
        Check {
            code: "RD-L1",
            name: "Lane width",
            standard: "Design practice: 3.0 m minimum lane",
            severity: pass_fail(lane_width >= 3.0),
            message: format!(
                "Lane width {lane_width:.2} m {} 3.00 m minimum",
                if lane_width >= 3.0 { "≥" } else { "<" }
            ),
            value: json!(round_to(lane_width, 2)),
            limit: json!(3.0),
        },
        Check {
            code: "RD-F1",
            name: "Footpath width",
            standard: "Design practice: 1.5 m minimum footpath",
            severity: if footpath <= 0.0 {
                "pass"
            } else {
                pass_warning(footpath >= 1.5)
            },
            message: if footpath <= 0.0 {
                "No footpath provided".to_string()
            } else {
                format!(
                    "Footpath {footpath:.2} m {} 1.50 m minimum",
                    if footpath >= 1.5 { "≥" } else { "<" }
                )
            },
            value: json!(footpath),
            limit: json!(1.5),
        },
        Check {
            code: "RD-S1",
            name: "Subgrade strength",
            standard: "Design practice: CBR of at least 3%",
            severity: if cbr >= 3.0 {
                "pass"
            } else if cbr >= 2.0 {
                "warning"
            } else {
                "fail"
            },
            message: format!(
                "Subgrade CBR {cbr}% {} 3% minimum. Below 2% needs ground improvement",
                if cbr >= 3.0 { "≥" } else { "<" }
            ),
            value: json!(cbr),
            limit: json!(3.0),
        },
    ]
}

fn check_detention_pond(p: &Value) -> Vec<Check> {
    let batter = num(p, "batter_h", 3.0);
    let depth = num(p, "depth_m", 2.0);
    let storage = num(p, "storage_m3", 0.0);
    let required = num(p, "required_m3", 0.0);

    vec![
        Check {
            code: "PD-B1",
            name: "Batter slope",
            standard: "Design practice: 1 in 3 or flatter for safe egress",
            severity: pass_fail(batter >= 3.0),
            message: format!(
                "Batter 1 in {batter:.1} {} 1 in 3 minimum",
                if batter >= 3.0 { "≥" } else { "<" }
            ),
            value: json!(batter),
            limit: json!(3.0),
        },
        Check {
            code: "PD-D1",
            name: "Storage depth",
            standard: "Design practice: 2.0 m maximum before fencing and an egress review",
            severity: pass_warning(depth <= 2.0),
            message: format!(
                "Storage depth {depth:.2} m {} 2.00 m",
                if depth <= 2.0 { "≤" } else { ">" }
            ),
            value: json!(round_to(depth, 2)),
            limit: json!(2.0),
        },
        Check {
            code: "PD-V1",
            name: "Storage volume",
            standard: "Detention sizing: constant-intensity estimate",
            // 0.1% tolerance: a design sized exactly to the requirement is not failed by rounding.
            severity: pass_fail(storage >= required * 0.999),
            message: format!(
                "Storage {storage:.0} m³ {} {required:.0} m³ required",
                if storage >= required * 0.999 {
                    "≥"
                } else {
                    "<"
                }
            ),
            value: json!(round_to(storage, 1)),
            limit: json!(round_to(required, 1)),
        },
    ]
}

fn check_bridge_span(p: &Value) -> Vec<Check> {
    let span = num(p, "span", 0.0);
    let depth = num(p, "depth", 0.0);
    let width = num(p, "deck_width", 0.0);
    // The generator supplies these from its strip analysis. Missing values fail, not pass.
    let moment_margin = num(p, "moment_margin", 0.0);
    let shear_ratio = num(p, "shear_ratio", f64::INFINITY);
    let reviewed = flag(p, "engineer_reviewed", false);
    let span_depth = if depth > 0.0 {
        span / depth
    } else {
        f64::INFINITY
    };

    vec![
        Check {
            code: "AS5100-M1",
            name: "Moment capacity",
            standard: "AS 5100.5 §8.1 (simplified)",
            severity: pass_fail(moment_margin >= 1.0),
            message: format!("Capacity is {moment_margin:.2} × the design moment (1.00 minimum)"),
            value: json!(round_to(moment_margin, 2)),
            limit: json!(1.0),
        },
        Check {
            code: "AS5100-V1",
            name: "Shear capacity",
            standard: "AS 5100.5 §8.2 (simplified)",
            severity: pass_fail(shear_ratio <= 1.0),
            message: format!(
                "Design shear uses {:.0}% of the shear capacity (100% maximum)",
                shear_ratio * 100.0
            ),
            value: json!(round_to(shear_ratio, 2)),
            limit: json!(1.0),
        },
        Check {
            code: "AS5100-D1",
            name: "Span to depth ratio",
            standard: "Design practice (indicative): about 30 for a simply supported slab",
            severity: pass_warning(span_depth <= 30.0),
            message: format!(
                "Span to depth {:.1} {} 30 (deflection is not calculated)",
                span_depth,
                if span_depth <= 30.0 { "≤" } else { ">" }
            ),
            value: json!(round_to(span_depth.min(999.0), 1)),
            limit: json!(30.0),
        },
        Check {
            code: "AS5100-S1",
            name: "Solid slab span range",
            standard: "Design practice (indicative): solid slabs to about 25 m",
            severity: pass_warning(span <= 25.0),
            message: format!(
                "Span {span} m {} 25 m. Longer spans need girders, which are not modelled",
                if span <= 25.0 { "≤" } else { ">" }
            ),
            value: json!(span),
            limit: json!(25.0),
        },
        Check {
            code: "AS5100-W1",
            name: "Minimum deck width",
            standard: "Design practice (indicative): 3.0 m for a footway or cycleway",
            severity: pass_warning(width >= 3.0),
            message: format!(
                "Deck width {width} m {} 3.0 m",
                if width >= 3.0 { "≥" } else { "<" }
            ),
            value: json!(width),
            limit: json!(3.0),
        },
        Check {
            code: "AS5100-EN1",
            name: "Engineer sign-off",
            standard: "AS 5100 §1.3",
            severity: if reviewed {
                "pass"
            } else if span > 6.0 {
                "fail"
            } else {
                "warning"
            },
            message: "Bridges must be signed off by a chartered engineer before construction."
                .to_string(),
            value: json!(reviewed),
            limit: json!(true),
        },
    ]
}

fn check_culvert_pipe(p: &Value) -> Vec<Check> {
    let margin = num(p, "capacity_margin", 0.0);
    let velocity = num(p, "velocity_m_s", 0.0);
    let cover = num(p, "cover", 0.0);
    let bore = num(p, "diameter_mm", 0.0);
    let cover_severity = if cover >= 0.6 {
        "pass"
    } else if cover >= 0.3 {
        "warning"
    } else {
        "fail"
    };
    vec![
        Check {
            code: "CULV-CAP",
            name: "Full-bore capacity",
            standard: "Design practice: Manning n = 0.013, full bore",
            severity: pass_fail(margin >= 1.0),
            message: format!("Capacity is {margin:.2} × the design flow (1.00 minimum)"),
            value: json!(round_to(margin, 2)),
            limit: json!(1.0),
        },
        Check {
            code: "CULV-V",
            name: "Velocity",
            standard: "Design practice (indicative): 0.6 to 6 m/s",
            severity: pass_warning((0.6..=6.0).contains(&velocity)),
            message: format!("Full-bore velocity {velocity:.2} m/s (0.6 to 6 m/s guideline)"),
            value: json!(round_to(velocity, 2)),
            limit: json!([0.6, 6.0]),
        },
        Check {
            code: "CULV-C",
            name: "Cover over the pipe",
            standard: "Design practice (indicative): 0.6 m under roads",
            severity: cover_severity,
            message: format!(
                "Cover {cover:.2} m (0.6 m recommended under roads, 0.3 m absolute minimum)"
            ),
            value: json!(round_to(cover, 2)),
            limit: json!(0.6),
        },
        Check {
            code: "CULV-D",
            name: "Minimum practical bore",
            standard: "Design practice (indicative): 375 mm for maintenance access",
            severity: pass_warning(bore >= 375.0),
            message: format!("Bore {bore:.0} mm (375 mm minimum for maintenance)"),
            value: json!(bore),
            limit: json!(375),
        },
    ]
}

fn check_pump_station(p: &Value) -> Vec<Check> {
    let cycle = num(p, "cycle_min", 0.0);
    let starts = num(p, "starts_per_hour", f64::INFINITY);
    let inflow = num(p, "inflow_l_s", 0.0);
    let standby = flag(p, "standby_pump", false);
    let diameter = num(p, "well_diameter_m", 0.0);
    vec![
        Check {
            code: "PS-CYC",
            name: "Pump cycle time",
            standard: "Design practice (indicative): 10 min minimum",
            severity: pass_warning(cycle >= 10.0),
            message: format!("Cycle time {cycle:.1} min (10 min minimum)"),
            value: json!(round_to(cycle, 1)),
            limit: json!(10),
        },
        Check {
            code: "PS-STARTS",
            name: "Pump starts per hour",
            standard: "Design practice (indicative): 6 starts/h for motors",
            severity: pass_warning(starts <= 6.0),
            message: format!("{starts:.1} starts per hour (6 maximum)"),
            value: json!(round_to(starts.min(999.0), 1)),
            limit: json!(6),
        },
        Check {
            code: "PS-STBY",
            name: "Standby pump",
            standard: "Design practice (indicative): standby above 20 L/s",
            severity: if inflow > 20.0 && !standby {
                "warning"
            } else {
                "pass"
            },
            message: if standby {
                "A standby pump is provided".to_string()
            } else {
                format!("No standby pump at {inflow:.0} L/s inflow (recommended above 20 L/s)")
            },
            value: json!(standby),
            limit: json!(true),
        },
        Check {
            code: "PS-DIA",
            name: "Wet well diameter",
            standard: "Design practice (indicative): 1.2 m minimum for access",
            severity: pass_fail(diameter >= 1.2),
            message: format!("Well diameter {diameter:.2} m (1.2 m minimum)"),
            value: json!(round_to(diameter, 2)),
            limit: json!(1.2),
        },
    ]
}

fn check_swale(p: &Value) -> Vec<Check> {
    let velocity = num(p, "velocity_m_s", 0.0);
    let margin = num(p, "capacity_margin", 0.0);
    let drain = num(p, "drain_hours", f64::INFINITY);
    let length = num(p, "length_m", 0.0);
    vec![
        Check {
            code: "SW-V",
            name: "Design velocity",
            standard: "Design practice (indicative): 0.5 m/s for vegetated swales",
            severity: pass_warning(velocity <= 0.5),
            message: format!("Design velocity {velocity:.2} m/s (0.5 m/s maximum)"),
            value: json!(round_to(velocity, 2)),
            limit: json!(0.5),
        },
        Check {
            code: "SW-CAP",
            name: "Capacity at the vegetation limit",
            standard: "Design practice: capacity ≥ design flow",
            severity: pass_fail(margin >= 1.0),
            message: format!("Capacity is {margin:.2} × the design flow (1.00 minimum)"),
            value: json!(round_to(margin, 2)),
            limit: json!(1.0),
        },
        Check {
            code: "SW-DRAIN",
            name: "Drain-down time",
            standard: "Design practice (indicative): drained within 48 h",
            severity: pass_fail(drain <= 48.0),
            message: format!("Ponded water drains in {drain:.1} h (48 h maximum)"),
            value: json!(round_to(drain.min(999.0), 1)),
            limit: json!(48),
        },
        Check {
            code: "SW-LEN",
            name: "Flow path length",
            standard: "Design practice (indicative): 30 m for treatment",
            severity: pass_warning(length >= 30.0),
            message: format!("Length {length:.0} m (30 m minimum for treatment)"),
            value: json!(round_to(length, 0)),
            limit: json!(30),
        },
    ]
}

fn check_carpark(p: &Value) -> Vec<Check> {
    let bay_w = num(p, "bay_width_m", 0.0);
    let aisle = num(p, "aisle_width_m", 0.0);
    let cbr = num(p, "subgrade_cbr", 0.0);
    let asphalt = num(p, "asphalt_mm", 0.0);
    vec![
        Check {
            code: "CP-BAY",
            name: "Bay width",
            standard: "AS/NZS 2890.1 (indicative): 2.4 m minimum",
            severity: pass_warning(bay_w >= 2.4),
            message: format!("Bay width {bay_w:.2} m (2.4 m minimum)"),
            value: json!(round_to(bay_w, 2)),
            limit: json!(2.4),
        },
        Check {
            code: "CP-AISLE",
            name: "Aisle width",
            standard: "AS/NZS 2890.1 (indicative): 6.0 m for 90° bays",
            severity: pass_warning(aisle >= 6.0),
            message: format!("Aisle {aisle:.2} m (6.0 m for 90° bays)"),
            value: json!(round_to(aisle, 2)),
            limit: json!(6.0),
        },
        Check {
            code: "CP-CBR",
            name: "Subgrade strength",
            standard: "Pavement practice: CBR 3 minimum without a special design",
            severity: pass_fail(cbr >= 3.0),
            message: format!("Subgrade CBR {cbr:.1} (3 minimum)"),
            value: json!(round_to(cbr, 1)),
            limit: json!(3),
        },
        Check {
            code: "CP-ASPH",
            name: "Asphalt thickness",
            standard: "Pavement practice (indicative): 40 mm minimum surfacing",
            severity: pass_warning(asphalt >= 40.0),
            message: format!("Asphalt {asphalt:.0} mm (40 mm minimum)"),
            value: json!(round_to(asphalt, 0)),
            limit: json!(40),
        },
    ]
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    fn severity(results: &Value, code: &str) -> String {
        results["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["code"] == code)
            .unwrap()["severity"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn bridge_moment_fails_below_capacity() {
        let r = check(
            "bridge_span",
            &json!({"span": 20, "depth": 1.2, "deck_width": 8, "moment_margin": 0.9, "shear_ratio": 0.5}),
        );
        assert_eq!(severity(&r, "AS5100-M1"), "fail");
        assert_eq!(severity(&r, "AS5100-V1"), "pass");
    }

    #[test]
    fn bridge_missing_inputs_do_not_pass() {
        let r = check("bridge_span", &json!({}));
        assert_eq!(severity(&r, "AS5100-M1"), "fail");
        assert_eq!(severity(&r, "AS5100-V1"), "fail");
    }
}

/// The numeric inputs each design type's rules need. A check run without them would otherwise
/// fall back to defaults and could pass a design that was never measured.
fn required_inputs(design_type: &str) -> Option<&'static [&'static str]> {
    Some(match design_type {
        "retaining_wall" => &[
            "height",
            "embedment_depth",
            "overturning_ratio",
            "sliding_ratio",
            "surcharge_kpa",
        ],
        "strip_foundation" => &[
            "load_kn_per_m",
            "bearing_capacity_kpa",
            "width",
            "wall_thickness",
            "depth",
        ],
        "box_culvert" => &["span", "height", "cover"],
        "stormwater_pipe" => &["diameter_mm", "slope_percent", "depth_m"],
        "road_cross_section" => &[
            "carriageway_width",
            "lanes",
            "footpath_width",
            "subgrade_cbr",
        ],
        "detention_pond" => &["batter_h", "depth_m", "storage_m3", "required_m3"],
        "culvert_pipe" => &["capacity_margin", "velocity_m_s", "cover", "diameter_mm"],
        "pump_station" => &["cycle_min", "starts_per_hour", "well_diameter_m"],
        "swale" => &["velocity_m_s", "capacity_margin", "drain_hours", "length_m"],
        "carpark" => &["bay_width_m", "aisle_width_m", "subgrade_cbr", "asphalt_mm"],
        "bridge_span" => &[
            "span",
            "depth",
            "deck_width",
            "moment_margin",
            "shear_ratio",
        ],
        _ => return None,
    })
}

/// Checks a compliance request before it runs. `Err` carries a message fit for a 422 response.
pub fn validate_request(design_type: &str, params: &Value) -> Result<(), String> {
    let required = required_inputs(design_type)
        .ok_or_else(|| format!("No compliance rules for design type '{design_type}'"))?;
    if !params.is_object() {
        return Err("params must be an object".to_string());
    }
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|key| value_to_f64(params.get(*key)).is_none())
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Missing or non-numeric inputs: {}",
            missing.join(", ")
        ))
    }
}

#[cfg(test)]
mod request_tests {
    use super::*;

    #[test]
    fn unknown_design_type_is_refused() {
        assert!(validate_request("bridge", &json!({})).is_err());
    }

    #[test]
    fn missing_input_is_named() {
        let err =
            validate_request("box_culvert", &json!({"span": 2.4, "height": 1.8})).unwrap_err();
        assert!(err.contains("cover"), "{err}");
    }

    #[test]
    fn complete_input_is_accepted() {
        assert!(
            validate_request(
                "box_culvert",
                &json!({"span": 2.4, "height": 1.8, "cover": 1.0})
            )
            .is_ok()
        );
    }
}
