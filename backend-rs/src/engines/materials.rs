use serde_json::{Value, json};

pub struct MaterialDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub properties: Value,
    pub unit_cost: f64,
    pub density: f64,
    pub strength: f64,
    pub carbon_footprint: f64,
    pub standards: &'static [&'static str],
}

const CONCRETE_STANDARDS: &[&str] = &["AS 1379", "NZS 3101"];

fn database() -> Vec<MaterialDef> {
    vec![
        MaterialDef {
            id: "conc_20mpa",
            name: "Concrete 20 MPa",
            category: "concrete",
            properties: json!({"compressive_strength": 20, "workability": "normal", "max_aggregate": 20}),
            unit_cost: 320.0,
            density: 2400.0,
            strength: 20.0,
            carbon_footprint: 0.18,
            standards: CONCRETE_STANDARDS,
        },
        MaterialDef {
            id: "conc_25mpa",
            name: "Concrete 25 MPa",
            category: "concrete",
            properties: json!({"compressive_strength": 25, "workability": "normal", "max_aggregate": 20}),
            unit_cost: 345.0,
            density: 2400.0,
            strength: 25.0,
            carbon_footprint: 0.19,
            standards: CONCRETE_STANDARDS,
        },
        MaterialDef {
            id: "conc_30mpa",
            name: "Concrete 30 MPa",
            category: "concrete",
            properties: json!({"compressive_strength": 30, "workability": "normal", "max_aggregate": 20}),
            unit_cost: 375.0,
            density: 2400.0,
            strength: 30.0,
            carbon_footprint: 0.20,
            standards: CONCRETE_STANDARDS,
        },
        MaterialDef {
            id: "steel_rebar_16mm",
            name: "Reinforcing Steel 16mm",
            category: "steel",
            properties: json!({"diameter": 16, "grade": "500E", "yield_strength": 500}),
            unit_cost: 3.20,
            density: 7850.0,
            strength: 500.0,
            carbon_footprint: 2.1,
            standards: &["AS/NZS 4671"],
        },
        MaterialDef {
            id: "timber_pine_rg15",
            name: "Pine Radiata RG15",
            category: "timber",
            properties: json!({"grade": "RG15", "moisture_content": 15, "treatment": "H3"}),
            unit_cost: 1850.0,
            density: 450.0,
            strength: 15.0,
            carbon_footprint: -0.8,
            standards: &["AS/NZS 1748"],
        },
        MaterialDef {
            id: "aggregate_gap20",
            name: "Gap 20 Basecourse",
            category: "aggregates",
            properties: json!({"grading": "GP20", "cbr": 80, "maximum_size": 20}),
            unit_cost: 42.0,
            density: 2000.0,
            strength: 80.0,
            carbon_footprint: 0.03,
            standards: &["AS/NZS 2758"],
        },
    ]
}

fn material_json(material: &MaterialDef) -> Value {
    json!({
        "id": material.id,
        "name": material.name,
        "category": material.category,
        "properties": material.properties,
        "unit_cost": material.unit_cost,
        "density": material.density,
        "strength": material.strength,
        "carbon_footprint": material.carbon_footprint,
        "standards": material.standards,
        "supplier_ids": [],
    })
}

pub fn get(material_id: &str) -> Option<Value> {
    database()
        .iter()
        .find(|m| m.id == material_id)
        .map(material_json)
}

pub fn carbon_footprint(material_id: &str, quantity: f64) -> f64 {
    database()
        .iter()
        .find(|m| m.id == material_id)
        .map(|m| m.carbon_footprint * quantity)
        .unwrap_or(0.0)
}

/// Catalogue rate, density and carbon factor for a material: `(unit_cost, density, carbon_per_kg)`.
/// `unit_cost` is per the catalogue unit (m³ for concrete, kg for steel, tonne for aggregate),
/// `density` is in kg/m³.
pub fn rate(material_id: &str) -> Option<(f64, f64, f64)> {
    database()
        .iter()
        .find(|m| m.id == material_id)
        .map(|m| (m.unit_cost, m.density, m.carbon_footprint))
}
