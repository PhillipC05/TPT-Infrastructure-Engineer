use serde_json::{Value, json};

use crate::engines::ai::AiEngine;
use crate::util::iso_or_now;

fn rule_based(question: &str, context_project_id: Option<&str>) -> Value {
    let q = question.to_lowercase();
    // Every branch below assigns all three, so no placeholder initial values are needed.
    let response: String;
    let references: Vec<&str>;
    let confidence: f64;

    if q.contains("concrete") && q.contains("strength") {
        response = "Standard concrete strength classes (AS 3600 / NZS 3101):\n\
• C16/20 — residential slabs & footings (20 MPa char.)\n\
• C20/25 — general structural elements (25 MPa)\n\
• C25/30 — beams, columns, suspended slabs (30 MPa)\n\
• C32/40 — high-load structures, bridges (40 MPa)\n\
• C40/50 — pre-stressed concrete (50 MPa)\n\n\
Min cement content: 240 kg/m³ | Max w/c ratio: 0.65"
            .to_string();
        references = vec!["AS 3600-2018", "NZS 3101:2006"];
        confidence = 0.95;
    } else if q.contains("steel") && q.contains("grade") {
        response = "Structural steel grades (AS/NZS 3679.1):\n\
• Grade 250 — light sections, gussets\n\
• Grade 300 — general purpose (300 MPa yield)\n\
• Grade 350 — standard structural (350 MPa yield)\n\
• Grade 450 — high strength (450 MPa yield)\n\n\
E = 200 GPa | ν = 0.3 | α = 12×10⁻⁶ /°C"
            .to_string();
        references = vec!["AS/NZS 3679.1:2016", "AS/NZS 4671:2001"];
        confidence = 0.92;
    } else if q.contains("excavation") || q.contains("trench") {
        response = "Standard batter angles:\n\
• Rock: 1H:0.5V (63°)\n\
• Stiff clay: 1H:1V (45°)\n\
• Medium clay: 1H:1.5V (33°)\n\
• Sand/gravel: 1H:2V (26°)\n\
• Saturated sand: 1H:3V (18°)\n\n\
Trench shoring required for depths > 1.5 m (WorkSafe)."
            .to_string();
        references = vec!["AS 2870-2011", "WorkSafe Excavation Guidelines"];
        confidence = 0.88;
    } else if q.contains("weather") && q.contains("concrete") {
        response = "Avoid pouring concrete when:\n\
• Temp < 5°C (without cold-weather procedures)\n\
• Rain forecast within 6 hours\n\
• Wind > 30 km/h (rapid evaporation)\n\
• Temp > 35°C (without hot-weather measures)\n\n\
Min curing: 7 days normal / 3 days with accelerator."
            .to_string();
        references = vec!["ACI 305R", "ACI 306R"];
        confidence = 0.91;
    } else if q.contains("retaining wall") || q.contains("retaining") {
        response = "Retaining wall design checklist (AS 4678):\n\
• Embedment ≥ 30% of retained height\n\
• Drainage layer behind wall mandatory\n\
• Stability: OT ratio ≥ 1.5, sliding ratio ≥ 1.5\n\
• Surcharge allowance: min 5 kPa residential\n\
• Walls > 1.5 m require engineer sign-off"
            .to_string();
        references = vec!["AS 4678-2002"];
        confidence = 0.90;
    } else if q.contains("foundation") || q.contains("footing") {
        response = "Foundation sizing rules of thumb (AS 2870):\n\
• Strip footing width ≥ 3 × wall thickness\n\
• Min depth: 300 mm (frost-free in NZ: 450 mm)\n\
• Bearing capacity: clay 75–200 kPa, rock 1000+ kPa\n\
• Settlement limit: 25 mm total, 15 mm differential"
            .to_string();
        references = vec!["AS 2870-2011", "NZS 3604:2011"];
        confidence = 0.89;
    } else {
        response = "I don't have a specific rule for that question in my built-in knowledge base. \
Configure an AI provider (AI_PROVIDER and AI_API_KEY in .env) for open-ended engineering queries, \
or ask about: concrete strength, steel grades, excavation, retaining walls, foundations, or weather concreting."
            .to_string();
        references = Vec::new();
        confidence = 0.35;
    }

    json!({
        "question": question,
        "context_project_id": context_project_id,
        "response": response,
        "confidence": confidence,
        "mode": "rule_based",
        "sources": ["Engineering Standards Database"],
        "references": references,
        "generated_at": iso_or_now(None),
    })
}

/// Engineering assistant. The configured provider (`AiEngine`) answers first. A local
/// OpenAI-compatible endpoint (`AI_ENABLED` with `AI_API_URL`) is used only when no provider is
/// configured. Rule-based answers are the last resort, and when a provider fails.
pub async fn answer(ai: &AiEngine, question: &str, context_project_id: Option<&str>) -> Value {
    let config = &ai.config;
    if ai.is_enabled() {
        return match ai.generate(question, "engineering_assistant").await {
            Ok(text) => answer_json(question, context_project_id, text, "ai", "ai_provider"),
            Err(err) => fallback(question, context_project_id, &err),
        };
    }
    if config.legacy_enabled && !config.api_url.is_empty() {
        return match ai.legacy_chat(question).await {
            Ok(text) => answer_json(question, context_project_id, text, "ai", "local_endpoint"),
            Err(err) => fallback(question, context_project_id, &err),
        };
    }
    rule_based(question, context_project_id)
}

fn answer_json(
    question: &str,
    context_project_id: Option<&str>,
    text: String,
    mode: &str,
    source: &str,
) -> Value {
    json!({
        "question": question,
        "context_project_id": context_project_id,
        "response": text,
        "confidence": 0.90,
        "mode": mode,
        "sources": [source],
        "references": [],
        "generated_at": iso_or_now(None),
    })
}

fn fallback(question: &str, context_project_id: Option<&str>, err: &str) -> Value {
    let mut answer = rule_based(question, context_project_id);
    if let Some(map) = answer.as_object_mut() {
        map.insert("mode".to_string(), json!("ai_fallback"));
        map.insert("ai_error".to_string(), json!(err));
    }
    answer
}
