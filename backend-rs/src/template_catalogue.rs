//! Built-in project templates: a starting catalogue of common infrastructure project types.
//!
//! Each template is stored as a `project_templates` row with `is_system = TRUE` and no
//! organisation, and is upserted by slug on every start (see [`ensure_system_templates`]).
//! The task phases and estimate lines are generic starting points, not quotes. The rates are
//! indicative placeholders for the user to replace with their own.

use serde_json::{Value, json};
use sqlx::PgPool;

/// A task phase: name, share of the project duration (percent), and the phases it follows
/// (indexes into the same slice).
type Phase = (&'static str, i32, &'static [usize]);

/// An estimate line: description, unit, quantity, indicative rate, category.
type Line = (&'static str, &'static str, f64, f64, &'static str);

const LINEAR: &[Phase] = &[
    ("Investigation and survey", 6, &[]),
    ("Design and consents", 16, &[0]),
    ("Procurement and tender", 10, &[1]),
    ("Site establishment and traffic management", 4, &[2]),
    ("Earthworks and subgrade", 16, &[3]),
    ("Drainage and services", 14, &[4]),
    ("Pavement or main construction", 18, &[5]),
    ("Surfacing, markings and finishing", 8, &[6]),
    ("Testing, as-builts and handover", 8, &[7]),
];

const PIPELINE: &[Phase] = &[
    ("Survey and utility location", 6, &[]),
    ("Design and consents", 16, &[0]),
    ("Procurement of pipe and materials", 10, &[1]),
    ("Site establishment and traffic management", 4, &[2]),
    ("Trenching and bedding", 16, &[3]),
    ("Pipe laying and jointing", 18, &[4]),
    ("Manholes and structures", 10, &[4]),
    ("Backfill and compaction", 8, &[5, 6]),
    ("Pressure testing, CCTV and commissioning", 6, &[7]),
    ("Reinstatement, as-builts and handover", 6, &[8]),
];

const STRUCTURE: &[Phase] = &[
    ("Geotechnical investigation and survey", 7, &[]),
    ("Design and consents", 17, &[0]),
    ("Procurement and tender", 9, &[1]),
    ("Site establishment", 4, &[2]),
    ("Excavation and ground preparation", 10, &[3]),
    ("Foundations", 14, &[4]),
    ("Structure construction", 21, &[5]),
    ("Backfill and drainage", 7, &[6]),
    ("Finishing and surfacing", 5, &[7]),
    ("QA testing, as-builts and handover", 6, &[8]),
];

const EARTHWORKS: &[Phase] = &[
    ("Investigation and survey", 7, &[]),
    ("Design and consents", 17, &[0]),
    ("Erosion and sediment control", 5, &[1]),
    ("Clearing and topsoil strip", 8, &[2]),
    ("Bulk earthworks and compaction", 28, &[3]),
    ("Drainage and services", 12, &[4]),
    ("Finishing, topsoil and landscaping", 11, &[5]),
    ("Testing, certification and handover", 12, &[6]),
];

const MARINE: &[Phase] = &[
    ("Bathymetric and geotechnical investigation", 8, &[]),
    ("Design and coastal consents", 22, &[0]),
    ("Procurement and tender", 10, &[1]),
    ("Site setup and marine access", 5, &[2]),
    ("Piling or foundation works", 20, &[3]),
    ("Superstructure or armour placement", 20, &[4]),
    ("Fit-out and finishing", 8, &[5]),
    ("Commissioning, as-builts and handover", 7, &[6]),
];

const BUILDING: &[Phase] = &[
    ("Concept design and feasibility", 8, &[]),
    ("Developed design and building consent", 14, &[0]),
    ("Procurement and tender", 8, &[1]),
    ("Site preparation and foundations", 12, &[2]),
    ("Structure", 16, &[3]),
    ("Building envelope", 12, &[4]),
    ("Services and fit-out", 14, &[5]),
    ("Finishes", 8, &[6]),
    ("Inspections, code compliance and handover", 8, &[7]),
];

const UTILITY: &[Phase] = &[
    ("Survey and design", 15, &[]),
    ("Approvals and network access", 15, &[0]),
    ("Procurement", 10, &[1]),
    ("Trenching and ducting", 25, &[2]),
    ("Cable or equipment installation", 20, &[3]),
    ("Testing and commissioning", 8, &[4]),
    ("Reinstatement and handover", 7, &[5]),
];

const ROAD_LINES: &[Line] = &[
    (
        "Traffic management (indicative)",
        "ls",
        1.0,
        15000.0,
        "Preliminary and general",
    ),
    (
        "Excavation to subgrade (indicative)",
        "m3",
        1.0,
        35.0,
        "Earthworks",
    ),
    (
        "Basecourse supply and lay (indicative)",
        "m3",
        1.0,
        95.0,
        "Pavement",
    ),
    (
        "Asphalt or chipseal surfacing (indicative)",
        "m2",
        1.0,
        40.0,
        "Surfacing",
    ),
    ("Kerb and channel (indicative)", "m", 1.0, 110.0, "Drainage"),
];

const PIPE_LINES: &[Line] = &[
    (
        "Traffic management (indicative)",
        "ls",
        1.0,
        12000.0,
        "Preliminary and general",
    ),
    (
        "Trench excavation (indicative)",
        "m3",
        1.0,
        40.0,
        "Earthworks",
    ),
    (
        "Pipe supply and lay (indicative)",
        "m",
        1.0,
        320.0,
        "Pipework",
    ),
    (
        "Manhole supply and install (indicative)",
        "ea",
        1.0,
        6500.0,
        "Structures",
    ),
    (
        "Backfill and reinstatement (indicative)",
        "m",
        1.0,
        120.0,
        "Reinstatement",
    ),
];

const STRUCTURE_LINES: &[Line] = &[
    (
        "Site establishment (indicative)",
        "ls",
        1.0,
        10000.0,
        "Preliminary and general",
    ),
    ("Excavation (indicative)", "m3", 1.0, 45.0, "Earthworks"),
    (
        "Concrete supply and place (indicative)",
        "m3",
        1.0,
        420.0,
        "Structure",
    ),
    (
        "Reinforcing steel supply and fix (indicative)",
        "t",
        1.0,
        3200.0,
        "Structure",
    ),
    (
        "Backfill and drainage (indicative)",
        "m3",
        1.0,
        80.0,
        "Drainage",
    ),
];

const EARTHWORKS_LINES: &[Line] = &[
    (
        "Erosion and sediment control (indicative)",
        "ls",
        1.0,
        8000.0,
        "Environmental",
    ),
    (
        "Topsoil strip and stockpile (indicative)",
        "m3",
        1.0,
        12.0,
        "Earthworks",
    ),
    (
        "Bulk cut to fill (indicative)",
        "m3",
        1.0,
        18.0,
        "Earthworks",
    ),
    (
        "Compaction testing (indicative)",
        "ea",
        1.0,
        180.0,
        "Testing",
    ),
    (
        "Topsoil and grass (indicative)",
        "m2",
        1.0,
        9.0,
        "Landscaping",
    ),
];

const MARINE_LINES: &[Line] = &[
    (
        "Mobilisation of marine plant (indicative)",
        "ls",
        1.0,
        45000.0,
        "Preliminary and general",
    ),
    (
        "Piles supply and drive (indicative)",
        "ea",
        1.0,
        9500.0,
        "Foundations",
    ),
    (
        "Concrete or rock armour (indicative)",
        "m3",
        1.0,
        260.0,
        "Structure",
    ),
    (
        "Fendering and furniture (indicative)",
        "ls",
        1.0,
        20000.0,
        "Fit-out",
    ),
];

const BUILDING_LINES: &[Line] = &[
    (
        "Preliminary and general (indicative)",
        "ls",
        1.0,
        40000.0,
        "Preliminary and general",
    ),
    (
        "Foundations and slab (indicative)",
        "m2",
        1.0,
        260.0,
        "Structure",
    ),
    (
        "Structure and envelope (indicative)",
        "m2",
        1.0,
        1900.0,
        "Structure",
    ),
    ("Services (indicative)", "m2", 1.0, 700.0, "Services"),
    ("Finishes (indicative)", "m2", 1.0, 500.0, "Finishes"),
];

const UTILITY_LINES: &[Line] = &[
    (
        "Traffic management (indicative)",
        "ls",
        1.0,
        8000.0,
        "Preliminary and general",
    ),
    (
        "Trenching and reinstatement (indicative)",
        "m",
        1.0,
        150.0,
        "Civil",
    ),
    (
        "Ducting supply and lay (indicative)",
        "m",
        1.0,
        45.0,
        "Civil",
    ),
    (
        "Cable or equipment supply (indicative)",
        "ls",
        1.0,
        25000.0,
        "Equipment",
    ),
    (
        "Testing and commissioning (indicative)",
        "ls",
        1.0,
        6000.0,
        "Commissioning",
    ),
];

struct Template {
    slug: &'static str,
    name: &'static str,
    sector: &'static str,
    category: &'static str,
    description: &'static str,
    /// Design generator template to open for this project type, where one exists.
    design: Option<&'static str>,
    phases: &'static [Phase],
    lines: &'static [Line],
    days: i32,
    contingency_pct: i32,
}

// A positional constructor keeps each catalogue entry on one line.
#[allow(clippy::too_many_arguments)]
const fn t(
    slug: &'static str,
    name: &'static str,
    sector: &'static str,
    category: &'static str,
    description: &'static str,
    design: Option<&'static str>,
    phases: &'static [Phase],
    lines: &'static [Line],
    days: i32,
    contingency_pct: i32,
) -> Template {
    Template {
        slug,
        name,
        sector,
        category,
        description,
        design,
        phases,
        lines,
        days,
        contingency_pct,
    }
}

const TRANSPORT: &str = "Transport";
const WATERS: &str = "Three waters";
const GROUND: &str = "Ground and structures";
const FLOOD: &str = "Flood and land";
const UTILITIES: &str = "Utilities";
const BUILDINGS: &str = "Buildings and general";

const DEMOLITION: &[Phase] = &[
    ("Hazardous materials survey and asbestos audit", 10, &[]),
    ("Design of demolition sequence and consents", 15, &[0]),
    ("Procurement and tender", 8, &[1]),
    ("Site establishment, isolation of services", 7, &[2]),
    ("Strip out and hazardous material removal", 18, &[3]),
    ("Structure demolition", 22, &[4]),
    (
        "Removal of foundations and below-ground structures",
        12,
        &[5],
    ),
    ("Backfill, grading and site reinstatement", 8, &[6]),
];

const DEMOLITION_LINES: &[Line] = &[
    (
        "Hazardous materials removal (indicative)",
        "m2",
        1.0,
        45.0,
        "Demolition",
    ),
    (
        "Structure demolition (indicative)",
        "m3",
        1.0,
        60.0,
        "Demolition",
    ),
    (
        "Waste disposal to landfill (indicative)",
        "t",
        1.0,
        180.0,
        "Disposal",
    ),
    (
        "Backfill and compaction (indicative)",
        "m3",
        1.0,
        40.0,
        "Earthworks",
    ),
    (
        "Traffic management (indicative)",
        "ls",
        1.0,
        5000.0,
        "Preliminary and general",
    ),
];

const CATALOGUE: &[Template] = &[
    // ---- Transport ----
    t(
        "local-road",
        "Local road construction",
        TRANSPORT,
        "Roads",
        "New or upgraded local road with kerb, channel and drainage.",
        Some("road_cross_section"),
        LINEAR,
        ROAD_LINES,
        150,
        10,
    ),
    t(
        "arterial-road",
        "Arterial road upgrade",
        TRANSPORT,
        "Roads",
        "Widening or rehabilitation of a higher-volume road.",
        Some("road_cross_section"),
        LINEAR,
        ROAD_LINES,
        270,
        12,
    ),
    t(
        "rural-road-reseal",
        "Rural road reseal and rehabilitation",
        TRANSPORT,
        "Roads",
        "Pavement repairs and resealing on a rural road.",
        Some("road_cross_section"),
        LINEAR,
        ROAD_LINES,
        90,
        8,
    ),
    t(
        "driveway",
        "Driveway or accessway",
        TRANSPORT,
        "Roads",
        "Private or shared accessway with drainage.",
        Some("road_cross_section"),
        LINEAR,
        ROAD_LINES,
        30,
        8,
    ),
    t(
        "carpark",
        "Carpark",
        TRANSPORT,
        "Roads",
        "Sealed carpark with markings, drainage and lighting.",
        Some("carpark"),
        LINEAR,
        ROAD_LINES,
        75,
        10,
    ),
    t(
        "footpath",
        "Footpath",
        TRANSPORT,
        "Pedestrian and cycle",
        "New or replacement footpath with kerb ramps.",
        None,
        LINEAR,
        ROAD_LINES,
        45,
        8,
    ),
    t(
        "shared-path",
        "Shared path or cycleway",
        TRANSPORT,
        "Pedestrian and cycle",
        "Off-road shared path with crossings and signage.",
        None,
        LINEAR,
        ROAD_LINES,
        100,
        10,
    ),
    t(
        "kerb-channel",
        "Kerb and channel renewal",
        TRANSPORT,
        "Roads",
        "Replacement of kerb and channel with reinstatement.",
        None,
        LINEAR,
        ROAD_LINES,
        40,
        8,
    ),
    t(
        "intersection",
        "Intersection upgrade or roundabout",
        TRANSPORT,
        "Roads",
        "Layout change, signals or roundabout construction.",
        None,
        LINEAR,
        ROAD_LINES,
        180,
        12,
    ),
    t(
        "traffic-signals",
        "Traffic signals",
        TRANSPORT,
        "Roads",
        "New signalised crossing or intersection.",
        None,
        UTILITY,
        UTILITY_LINES,
        90,
        10,
    ),
    t(
        "bus-stop",
        "Bus stop and shelter",
        TRANSPORT,
        "Public transport",
        "Bus stop pad, shelter and kerb works.",
        None,
        LINEAR,
        ROAD_LINES,
        30,
        8,
    ),
    t(
        "short-span-bridge",
        "Short-span bridge",
        TRANSPORT,
        "Bridges",
        "Single or multi-span bridge on abutments or piers.",
        Some("bridge_span"),
        STRUCTURE,
        STRUCTURE_LINES,
        365,
        15,
    ),
    t(
        "pedestrian-bridge",
        "Pedestrian bridge",
        TRANSPORT,
        "Bridges",
        "Footbridge or cycle bridge over a stream or road.",
        Some("bridge_span"),
        STRUCTURE,
        STRUCTURE_LINES,
        240,
        12,
    ),
    t(
        "rail-siding",
        "Rail siding or level crossing",
        TRANSPORT,
        "Rail",
        "Siding, track works or level crossing upgrade.",
        None,
        LINEAR,
        ROAD_LINES,
        200,
        15,
    ),
    t(
        "street-lighting",
        "Street lighting",
        TRANSPORT,
        "Roads",
        "New or replacement street lighting.",
        None,
        UTILITY,
        UTILITY_LINES,
        60,
        8,
    ),
    t(
        "asphalt-resurfacing",
        "Asphalt and chip-seal resurfacing",
        TRANSPORT,
        "Roads",
        "Resurfacing and pavement rehabilitation: repairs, planing and new asphalt or chip seal.",
        Some("road_cross_section"),
        LINEAR,
        ROAD_LINES,
        60,
        8,
    ),
    t(
        "road-safety-works",
        "Road safety works and traffic calming",
        TRANSPORT,
        "Road safety",
        "Guardrail or barrier installation, and traffic calming or speed management devices.",
        None,
        LINEAR,
        ROAD_LINES,
        75,
        10,
    ),
    t(
        "culvert-renewal",
        "Culvert renewal or replacement",
        TRANSPORT,
        "Drainage",
        "Replacement of an ageing road culvert, with diversion and reinstatement.",
        Some("box_culvert"),
        PIPELINE,
        PIPE_LINES,
        60,
        12,
    ),
    t(
        "bridge-strengthening",
        "Bridge strengthening and deck renewal",
        TRANSPORT,
        "Bridges",
        "Strengthening of an existing bridge and renewal of its deck and bearings.",
        Some("bridge_span"),
        STRUCTURE,
        STRUCTURE_LINES,
        200,
        18,
    ),
    // ---- Three waters ----
    t(
        "stormwater-pipeline",
        "Stormwater pipeline",
        WATERS,
        "Stormwater",
        "Stormwater main with manholes and connections.",
        Some("stormwater_pipe"),
        PIPELINE,
        PIPE_LINES,
        120,
        12,
    ),
    t(
        "stormwater-culvert",
        "Stormwater culvert",
        WATERS,
        "Stormwater",
        "Culvert crossing with headwalls and scour protection.",
        Some("box_culvert"),
        STRUCTURE,
        STRUCTURE_LINES,
        90,
        12,
    ),
    t(
        "swale-rain-garden",
        "Swale or rain garden",
        WATERS,
        "Stormwater",
        "Vegetated swale or bioretention for stormwater treatment.",
        Some("swale"),
        EARTHWORKS,
        EARTHWORKS_LINES,
        45,
        10,
    ),
    t(
        "detention-pond",
        "Detention pond",
        WATERS,
        "Stormwater",
        "Stormwater detention or retention pond with outlet structure.",
        Some("detention_pond"),
        EARTHWORKS,
        EARTHWORKS_LINES,
        150,
        12,
    ),
    t(
        "wastewater-gravity-main",
        "Wastewater gravity main",
        WATERS,
        "Wastewater",
        "Gravity sewer with manholes and house connections.",
        Some("stormwater_pipe"),
        PIPELINE,
        PIPE_LINES,
        150,
        15,
    ),
    t(
        "wastewater-pump-station",
        "Wastewater pump station",
        WATERS,
        "Wastewater",
        "Wet well, pumps, controls and emergency storage.",
        Some("pump_station"),
        STRUCTURE,
        STRUCTURE_LINES,
        300,
        15,
    ),
    t(
        "rising-main",
        "Rising main",
        WATERS,
        "Wastewater",
        "Pressure main from a pump station.",
        None,
        PIPELINE,
        PIPE_LINES,
        140,
        15,
    ),
    t(
        "water-supply-main",
        "Water supply main",
        WATERS,
        "Water supply",
        "Watermain with valves, hydrants and connections.",
        None,
        PIPELINE,
        PIPE_LINES,
        120,
        12,
    ),
    t(
        "reservoir",
        "Water reservoir",
        WATERS,
        "Water supply",
        "Water storage tank with pipework and access.",
        None,
        STRUCTURE,
        STRUCTURE_LINES,
        365,
        15,
    ),
    t(
        "water-treatment-upgrade",
        "Water treatment plant upgrade",
        WATERS,
        "Water supply",
        "Process or capacity upgrade at a treatment plant.",
        None,
        BUILDING,
        BUILDING_LINES,
        400,
        18,
    ),
    t(
        "manhole-replacement",
        "Manhole and structure replacement",
        WATERS,
        "Stormwater",
        "Renewal of manholes, sumps and chambers.",
        None,
        PIPELINE,
        PIPE_LINES,
        60,
        10,
    ),
    t(
        "pipe-renewal",
        "Pipe relining or renewal",
        WATERS,
        "Wastewater",
        "Trenchless relining or open-trench renewal of ageing pipes.",
        None,
        PIPELINE,
        PIPE_LINES,
        90,
        12,
    ),
    t(
        "water-service-connections",
        "Water service connections",
        WATERS,
        "Water supply",
        "Connections from the water main to individual properties, with meters and boundary valves.",
        None,
        PIPELINE,
        PIPE_LINES,
        45,
        8,
    ),
    t(
        "wastewater-service-connections",
        "Wastewater service connections",
        WATERS,
        "Wastewater",
        "Lateral connections from the sewer main to individual properties, with inspection points.",
        None,
        PIPELINE,
        PIPE_LINES,
        45,
        8,
    ),
    t(
        "stormwater-treatment-device",
        "Stormwater treatment device",
        WATERS,
        "Stormwater",
        "Gross pollutant trap or filter cartridge system installed on a stormwater outlet.",
        None,
        PIPELINE,
        PIPE_LINES,
        40,
        10,
    ),
    t(
        "pressure-reducing-valve",
        "Pressure-reducing valve or booster station",
        WATERS,
        "Water supply",
        "Pressure zone control chamber, or a small booster pump station on the water network.",
        None,
        STRUCTURE,
        STRUCTURE_LINES,
        120,
        12,
    ),
    // ---- Ground and structures ----
    t(
        "retaining-wall",
        "Retaining wall",
        GROUND,
        "Retaining",
        "Concrete, timber, gabion or sheet pile retaining wall.",
        Some("retaining_wall"),
        STRUCTURE,
        STRUCTURE_LINES,
        90,
        12,
    ),
    t(
        "strip-foundation",
        "Strip foundation or slab",
        GROUND,
        "Foundations",
        "Strip footings or a ground-bearing slab.",
        Some("strip_foundation"),
        STRUCTURE,
        STRUCTURE_LINES,
        45,
        10,
    ),
    t(
        "piled-foundation",
        "Piled foundation",
        GROUND,
        "Foundations",
        "Bored or driven piles with pile caps.",
        None,
        STRUCTURE,
        STRUCTURE_LINES,
        120,
        15,
    ),
    t(
        "earthworks",
        "Earthworks and bulk fill",
        GROUND,
        "Earthworks",
        "Site cut and fill to design levels.",
        None,
        EARTHWORKS,
        EARTHWORKS_LINES,
        120,
        12,
    ),
    t(
        "slope-stabilisation",
        "Slope stabilisation",
        GROUND,
        "Earthworks",
        "Batter reshaping, soil nails, drainage or planting.",
        None,
        EARTHWORKS,
        EARTHWORKS_LINES,
        100,
        18,
    ),
    t(
        "boundary-wall",
        "Boundary or acoustic wall",
        GROUND,
        "Retaining",
        "Freestanding boundary or noise wall.",
        None,
        STRUCTURE,
        STRUCTURE_LINES,
        60,
        10,
    ),
    t(
        "box-culvert-underpass",
        "Box culvert or underpass",
        GROUND,
        "Structures",
        "Precast or cast-in-place box culvert or underpass.",
        Some("box_culvert"),
        STRUCTURE,
        STRUCTURE_LINES,
        120,
        12,
    ),
    t(
        "wharf",
        "Wharf or jetty",
        GROUND,
        "Marine",
        "Piled wharf, jetty or boat ramp.",
        None,
        MARINE,
        MARINE_LINES,
        365,
        20,
    ),
    t(
        "seawall",
        "Seawall or coastal protection",
        GROUND,
        "Marine",
        "Rock revetment, seawall or beach renourishment.",
        None,
        MARINE,
        MARINE_LINES,
        270,
        20,
    ),
    // ---- Flood and land ----
    t(
        "stopbank",
        "Stopbank or flood wall",
        FLOOD,
        "Flood protection",
        "Earth stopbank or concrete flood wall.",
        None,
        EARTHWORKS,
        EARTHWORKS_LINES,
        240,
        15,
    ),
    t(
        "stream-works",
        "Stream or channel works",
        FLOOD,
        "Flood protection",
        "Channel reshaping, erosion protection and planting.",
        None,
        EARTHWORKS,
        EARTHWORKS_LINES,
        120,
        15,
    ),
    t(
        "river-crossing",
        "River crossing",
        FLOOD,
        "Flood protection",
        "Ford, culvert or bridge crossing of a waterway.",
        None,
        STRUCTURE,
        STRUCTURE_LINES,
        200,
        18,
    ),
    t(
        "subdivision",
        "Subdivision civil works",
        FLOOD,
        "Land development",
        "Roads, three waters and earthworks for a subdivision.",
        None,
        EARTHWORKS,
        EARTHWORKS_LINES,
        365,
        12,
    ),
    t(
        "reserve-landscaping",
        "Reserve and landscaping works",
        FLOOD,
        "Land development",
        "Park, reserve or streetscape landscaping.",
        None,
        EARTHWORKS,
        EARTHWORKS_LINES,
        90,
        8,
    ),
    // ---- Utilities ----
    t(
        "power-telecom-ducting",
        "Power or telecom ducting",
        UTILITIES,
        "Ducting",
        "Underground ducts and chambers for power or telecom.",
        None,
        UTILITY,
        UTILITY_LINES,
        90,
        10,
    ),
    t(
        "trenching-reinstatement",
        "Trenching and reinstatement",
        UTILITIES,
        "Ducting",
        "Open trench for a service with full reinstatement.",
        None,
        UTILITY,
        UTILITY_LINES,
        45,
        8,
    ),
    t(
        "ev-solar-civil",
        "EV charging or solar civil works",
        UTILITIES,
        "Energy",
        "Foundations, ducting and cabling for chargers or solar.",
        None,
        UTILITY,
        UTILITY_LINES,
        60,
        10,
    ),
    // ---- Buildings and general ----
    t(
        "small-commercial-building",
        "Small commercial building",
        BUILDINGS,
        "Buildings",
        "Single-storey or small multi-storey commercial building.",
        None,
        BUILDING,
        BUILDING_LINES,
        420,
        12,
    ),
    t(
        "community-facility",
        "Community or sports facility",
        BUILDINGS,
        "Buildings",
        "Hall, changing rooms, pavilion or similar.",
        None,
        BUILDING,
        BUILDING_LINES,
        450,
        15,
    ),
    t(
        "demolition-decommissioning",
        "Demolition and decommissioning",
        BUILDINGS,
        "Demolition",
        "Strip-out and demolition of a structure or site, with hazardous material removal and reinstatement.",
        None,
        DEMOLITION,
        DEMOLITION_LINES,
        90,
        15,
    ),
    t(
        "blank",
        "Blank project",
        BUILDINGS,
        "General",
        "Start from scratch with no tasks or estimate lines.",
        None,
        &[],
        &[],
        90,
        10,
    ),
];

/// The `payload` stored with a template: defaults, a starter task list and starter estimate lines.
fn payload(tpl: &Template) -> Value {
    let tasks: Vec<Value> = tpl
        .phases
        .iter()
        .map(|(name, pct, deps)| {
            let days = ((tpl.days * pct) / 100).max(1);
            json!({"name": name, "days": days, "depends_on": deps})
        })
        .collect();
    let estimate_items: Vec<Value> = tpl
        .lines
        .iter()
        .map(|(description, unit, quantity, rate, category)| {
            json!({
                "description": description,
                "unit": unit,
                "quantity": quantity,
                "rate": rate,
                "category": category,
            })
        })
        .collect();
    json!({
        "duration_days": tpl.days,
        "contingency_pct": tpl.contingency_pct,
        "tasks": tasks,
        "estimate_items": estimate_items,
    })
}

/// Inserts or refreshes the built-in templates. Safe to run on every start: rows are matched
/// by slug, and organisation templates are never touched.
pub async fn ensure_system_templates(pool: &PgPool) -> Result<(), sqlx::Error> {
    for tpl in CATALOGUE {
        sqlx::query(
            "INSERT INTO project_templates \
               (slug, name, sector, category, description, design_template, payload, is_system) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE) \
             ON CONFLICT (slug) WHERE slug IS NOT NULL DO UPDATE SET \
               name = EXCLUDED.name, sector = EXCLUDED.sector, category = EXCLUDED.category, \
               description = EXCLUDED.description, design_template = EXCLUDED.design_template, \
               payload = EXCLUDED.payload, is_archived = FALSE, updated_at = NOW()",
        )
        .bind(tpl.slug)
        .bind(tpl.name)
        .bind(tpl.sector)
        .bind(tpl.category)
        .bind(tpl.description)
        .bind(tpl.design)
        .bind(payload(tpl))
        .execute(pool)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn slugs_are_unique() {
        let mut seen = HashSet::new();
        for tpl in CATALOGUE {
            assert!(seen.insert(tpl.slug), "duplicate slug {}", tpl.slug);
        }
    }

    #[test]
    fn phase_dependencies_point_backwards() {
        for tpl in CATALOGUE {
            for (i, (_, _, deps)) in tpl.phases.iter().enumerate() {
                assert!(
                    deps.iter().all(|d| *d < i),
                    "{}: phase {i} depends on a later phase",
                    tpl.slug
                );
            }
        }
    }

    #[test]
    fn phase_shares_total_one_hundred_percent() {
        for tpl in CATALOGUE.iter().filter(|t| !t.phases.is_empty()) {
            let total: i32 = tpl.phases.iter().map(|p| p.1).sum();
            assert_eq!(total, 100, "{}: phases total {total}%", tpl.slug);
        }
    }

    #[test]
    fn every_task_lasts_at_least_a_day() {
        for tpl in CATALOGUE {
            let p = payload(tpl);
            for task in p["tasks"].as_array().unwrap() {
                assert!(task["days"].as_i64().unwrap() >= 1);
            }
        }
    }
}
