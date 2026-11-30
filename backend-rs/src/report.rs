use serde_json::{Map, Value, json};

use crate::dto::{EstimateRow, ProjectRow, TaskRow};
use crate::util::{date_string, decimal_to_f64, round_to, title_case};

pub fn templates() -> Value {
    json!([
        {
            "template_id": "feasibility_standard",
            "name": "Standard Feasibility Report",
            "report_type": "feasibility",
            "version": "1.1.0",
            "sections": [
                {"section_id": "executive_summary",    "title": "Executive Summary",              "order": 1,  "required": true},
                {"section_id": "project_overview",     "title": "Project Overview",               "order": 2,  "required": true},
                {"section_id": "site_assessment",      "title": "Site Assessment",                "order": 3,  "required": false},
                {"section_id": "geotechnical_analysis","title": "Geotechnical Analysis",          "order": 4,  "required": false},
                {"section_id": "environmental_impact", "title": "Environmental Impact Assessment","order": 5,  "required": false},
                {"section_id": "cost_analysis",        "title": "Cost Analysis",                  "order": 6,  "required": false},
                {"section_id": "schedule_analysis",    "title": "Schedule Analysis",              "order": 7,  "required": false},
                {"section_id": "risk_assessment",      "title": "Risk Assessment",                "order": 8,  "required": false},
                {"section_id": "recommendations",      "title": "Recommendations",               "order": 9,  "required": true},
                {"section_id": "conclusion",           "title": "Conclusion",                    "order": 10, "required": true}
            ]
        },
        {
            "template_id": "cost_estimate_standard",
            "name": "Standard Cost Estimate Report",
            "report_type": "cost_estimate",
            "version": "1.1.0",
            "sections": [
                {"section_id": "summary",             "title": "Cost Summary",            "order": 1, "required": true},
                {"section_id": "assumptions",         "title": "Estimation Assumptions",  "order": 2, "required": true},
                {"section_id": "materials_breakdown", "title": "Materials Breakdown",     "order": 3, "required": false},
                {"section_id": "labour_breakdown",    "title": "Labour Breakdown",        "order": 4, "required": false},
                {"section_id": "plant_equipment",     "title": "Plant & Equipment",       "order": 5, "required": false},
                {"section_id": "overheads",           "title": "Overheads & Margin",      "order": 6, "required": false},
                {"section_id": "contingency",         "title": "Contingency Allowance",   "order": 7, "required": false},
                {"section_id": "total_cost",          "title": "Total Project Cost",      "order": 8, "required": true}
            ]
        },
        {
            "template_id": "tender_standard",
            "name": "Standard Tender Documentation",
            "report_type": "tender_documentation",
            "version": "1.1.0",
            "sections": [
                {"section_id": "invitation",             "title": "Invitation to Tender",     "order": 1, "required": true},
                {"section_id": "scope",                  "title": "Scope of Works",            "order": 2, "required": true},
                {"section_id": "specifications",         "title": "Technical Specifications",  "order": 3, "required": false},
                {"section_id": "pricing_schedule",       "title": "Pricing Schedule",          "order": 4, "required": false},
                {"section_id": "conditions",             "title": "Contract Conditions",       "order": 5, "required": false},
                {"section_id": "submission_requirements","title": "Submission Requirements",   "order": 6, "required": true}
            ]
        },
        {
            "template_id": "risk_assessment_standard",
            "name": "Risk Assessment Report",
            "report_type": "risk_assessment",
            "version": "1.1.0",
            "sections": [
                {"section_id": "risk_register", "title": "Risk Register",          "order": 1, "required": true},
                {"section_id": "mitigation",    "title": "Mitigation Strategies",  "order": 2, "required": true},
                {"section_id": "residual_risk", "title": "Residual Risk Summary",  "order": 3, "required": true}
            ]
        },
        {
            "template_id": "compliance_standard",
            "name": "Regulatory Compliance Report",
            "report_type": "compliance",
            "version": "1.1.0",
            "sections": [
                {"section_id": "regulatory_overview","title": "Regulatory Framework Overview","order": 1, "required": false},
                {"section_id": "compliance_checklist","title": "Compliance Checklist",        "order": 2, "required": true},
                {"section_id": "code_adherence",     "title": "Building Code Adherence",     "order": 3, "required": false},
                {"section_id": "certifications",     "title": "Required Certifications",     "order": 4, "required": false},
                {"section_id": "approval_pathway",   "title": "Approval Pathway",            "order": 5, "required": false}
            ]
        },
        {
            "template_id": "trade_breakdown_standard",
            "name": "Trade Breakdown Report",
            "report_type": "trade_breakdown",
            "version": "1.1.0",
            "sections": [
                {"section_id": "summary",      "title": "Trade Summary",      "order": 1,  "required": true},
                {"section_id": "civil",        "title": "Civil Works",        "order": 2,  "required": false},
                {"section_id": "structural",   "title": "Structural Works",   "order": 3,  "required": false},
                {"section_id": "architectural","title": "Architectural Works","order": 4,  "required": false},
                {"section_id": "mechanical",   "title": "Mechanical Works",   "order": 5,  "required": false},
                {"section_id": "electrical",   "title": "Electrical Works",   "order": 6,  "required": false},
                {"section_id": "plumbing",     "title": "Plumbing & Drainage","order": 7,  "required": false},
                {"section_id": "external",     "title": "External Works",     "order": 8,  "required": false},
                {"section_id": "labour_summary","title": "Labour Summary",    "order": 9,  "required": false},
                {"section_id": "programme",    "title": "Trade Programme",    "order": 10, "required": true}
            ]
        }
    ])
}

pub fn template_meta(template_id: &str) -> Option<Value> {
    templates().as_array().and_then(|items| {
        items
            .iter()
            .find(|item| item["template_id"].as_str() == Some(template_id))
            .cloned()
    })
}

pub fn fmt_money(value: f64) -> String {
    let negative = value < 0.0;
    let text = format!("{:.2}", value.abs());
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, "00"));
    let mut grouped = String::new();
    for (index, ch) in whole.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let grouped: String = grouped.chars().rev().collect();
    if negative {
        format!("-{grouped}.{fraction}")
    } else {
        format!("{grouped}.{fraction}")
    }
}

fn est_rows(items: &[&EstimateRow]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|item| {
                json!({
                    "description": item.description,
                    "quantity": decimal_to_f64(item.quantity),
                    "unit": item.unit,
                    "rate": decimal_to_f64(item.rate),
                    "amount": decimal_to_f64(item.amount),
                    "category": item.category.clone().unwrap_or_default(),
                })
            })
            .collect(),
    )
}

fn est_by_category(items: &[EstimateRow]) -> Value {
    let mut categories: Map<String, Value> = Map::new();
    for item in items {
        let category = item
            .category
            .as_deref()
            .filter(|c| !c.is_empty())
            .map(title_case)
            .unwrap_or_else(|| "General".to_string());
        let entry = categories.entry(category).or_insert_with(|| {
            json!({
                "subtotal": 0.0,
                "items": [],
            })
        });
        let amount = decimal_to_f64(item.amount);
        if let Some(map) = entry.as_object_mut() {
            let subtotal = map.get("subtotal").and_then(Value::as_f64).unwrap_or(0.0);
            map.insert(
                "subtotal".to_string(),
                json!(round_to(subtotal + amount, 2)),
            );
            if let Some(rows) = map.get_mut("items").and_then(Value::as_array_mut)
                && let Some(row) = est_rows(&[item])
                    .as_array()
                    .and_then(|a| a.first())
                    .cloned()
            {
                rows.push(row);
            }
        }
    }
    Value::Object(categories)
}

fn filter_category<'a>(items: &'a [EstimateRow], keywords: &[&str]) -> Vec<&'a EstimateRow> {
    items
        .iter()
        .filter(|item| {
            let category = item.category.as_deref().unwrap_or_default().to_lowercase();
            keywords.iter().any(|kw| category.contains(kw))
        })
        .collect()
}

fn sum_amounts(items: &[&EstimateRow]) -> f64 {
    items
        .iter()
        .map(|item| decimal_to_f64(item.amount))
        .sum::<f64>()
}

fn text_section(paragraphs: Vec<String>) -> Value {
    json!({"type": "text", "paragraphs": paragraphs})
}

fn estimate_table(items: &[&EstimateRow]) -> Value {
    json!({
        "type": "estimate_table",
        "items": est_rows(items),
        "total": round_to(sum_amounts(items), 2),
    })
}

pub fn build_section_content(
    section_id: &str,
    project: &ProjectRow,
    estimate_items: &[EstimateRow],
    schedule_tasks: &[TaskRow],
) -> Value {
    let total_cost: f64 = estimate_items
        .iter()
        .map(|item| decimal_to_f64(item.amount))
        .sum();
    let pname = project.name.clone();
    let client = project
        .client_name
        .clone()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "—".to_string());
    let status_display = project.status.replace('_', " ");

    match section_id {
        "executive_summary" => {
            let mut paragraphs = vec![format!(
                "This report provides a comprehensive assessment of {pname}."
            )];
            if total_cost != 0.0 {
                paragraphs.push(format!(
                    "The project is currently at status '{status_display}' with a total estimated construction cost of ${} NZD.",
                    fmt_money(total_cost)
                ));
            } else {
                paragraphs.push(format!(
                    "The project is currently at status '{status_display}'."
                ));
            }
            paragraphs.push(
                "This document has been prepared for review and approval by authorised personnel."
                    .to_string(),
            );
            text_section(paragraphs)
        }

        "project_overview" => json!({
            "type": "project_info",
            "fields": [
                {"label": "Project Name",    "value": project.name},
                {"label": "Project Number",  "value": project.project_number.clone().unwrap_or_else(|| "—".to_string())},
                {"label": "Client",          "value": client},
                {"label": "Status",          "value": title_case(&status_display)},
                {"label": "Start Date",      "value": project.start_date.map(date_string).unwrap_or_else(|| "—".to_string())},
                {"label": "End Date",        "value": project.end_date.map(date_string).unwrap_or_else(|| "—".to_string())},
                {"label": "Budget",          "value": project.budget.map(|b| format!("${} NZD", fmt_money(decimal_to_f64(b)))).unwrap_or_else(|| "—".to_string())},
                {"label": "Description",     "value": project.description.clone().unwrap_or_else(|| "—".to_string())},
            ],
        }),

        "site_assessment" => json!({
            "type": "project_info",
            "fields": [
                {"label": "Country", "value": project.country_code.clone().unwrap_or_else(|| "—".to_string())},
                {"label": "Latitude",  "value": project.latitude.filter(|v| *v != 0.0).map(|v| v.to_string()).unwrap_or_else(|| "—".to_string())},
                {"label": "Longitude", "value": project.longitude.filter(|v| *v != 0.0).map(|v| v.to_string()).unwrap_or_else(|| "—".to_string())},
            ],
            "note": "Detailed geospatial site assessment data should be attached as a separate survey report.",
        }),

        "geotechnical_analysis" | "environmental_impact" => {
            let label = if section_id == "geotechnical_analysis" {
                "Geotechnical"
            } else {
                "Environmental Impact"
            };
            text_section(vec![
                format!("{label} assessment for {pname}."),
                "A detailed investigation report should be referenced here. Key findings, soil classifications, bearing capacity, and any contamination data should be summarised in this section.".to_string(),
            ])
        }

        "summary" | "cost_analysis" | "total_cost" => json!({
            "type": "cost_summary",
            "total": round_to(total_cost, 2),
            "item_count": estimate_items.len(),
            "by_category": est_by_category(estimate_items),
            "items": est_rows(&estimate_items.iter().collect::<Vec<_>>()),
        }),

        "materials_breakdown" => {
            let mut items = filter_category(
                estimate_items,
                &["material", "materials", "supply", "supplies", "hardware", "concrete", "steel"],
            );
            if items.is_empty() {
                items = estimate_items.iter().collect();
            }
            estimate_table(&items)
        }

        "labour_breakdown" => {
            let items = filter_category(estimate_items, &["labour", "labor", "subcontract", "install"]);
            estimate_table(&items)
        }

        "plant_equipment" => {
            let items = filter_category(
                estimate_items,
                &["plant", "equipment", "machinery", "hire", "crane"],
            );
            estimate_table(&items)
        }

        "overheads" => {
            let items = filter_category(
                estimate_items,
                &[
                    "overhead",
                    "margin",
                    "profit",
                    "preliminary",
                    "prelim",
                    "management",
                ],
            );
            estimate_table(&items)
        }

        "contingency" => {
            let contingency_pct = 0.10;
            text_section(vec![
                format!(
                    "A contingency allowance of {}% has been applied to the base estimate.",
                    (contingency_pct * 100.0) as i64
                ),
                format!("Base estimate: ${} NZD", fmt_money(total_cost)),
                format!(
                    "Contingency ({}%): ${} NZD",
                    (contingency_pct * 100.0) as i64,
                    fmt_money(total_cost * contingency_pct)
                ),
                format!(
                    "Total including contingency: ${} NZD",
                    fmt_money(total_cost * (1.0 + contingency_pct))
                ),
            ])
        }

        "assumptions" => text_section(vec![
            "The following assumptions have been made in preparing this cost estimate:".to_string(),
            "• All rates are in New Zealand Dollars (NZD) and are exclusive of GST unless otherwise stated.".to_string(),
            "• Unit rates are based on current market conditions and may vary subject to tender.".to_string(),
            "• Quantities are based on preliminary design drawings and are subject to revision.".to_string(),
            "• Ground conditions are assumed to be suitable for standard construction methods.".to_string(),
            "• No allowance has been made for contaminated material removal unless specifically noted.".to_string(),
        ]),

        "schedule_analysis" | "programme" => {
            let tasks: Vec<Value> = schedule_tasks
                .iter()
                .map(|task| {
                    json!({
                        "name": task.name,
                        "start_date": date_string(task.start_date),
                        "end_date": date_string(task.end_date),
                        "duration": task.duration,
                        "progress": task.progress,
                        "status": task.status,
                        "assignee": task.assignee.clone().filter(|a| !a.is_empty()).unwrap_or_else(|| "—".to_string()),
                    })
                })
                .collect();
            json!({"type": "schedule_table", "tasks": tasks})
        }

        "risk_assessment" => json!({
            "type": "risk_table",
            "risks": [
                {"id": "R01", "description": "Ground conditions worse than anticipated", "likelihood": "Medium", "consequence": "High",   "rating": "High",   "mitigation": "Detailed geotechnical investigation prior to construction"},
                {"id": "R02", "description": "Material cost escalation",                "likelihood": "Medium", "consequence": "Medium", "rating": "Medium", "mitigation": "Lock in material prices early; include contingency"},
                {"id": "R03", "description": "Programme delays due to weather",         "likelihood": "Medium", "consequence": "Medium", "rating": "Medium", "mitigation": "Build weather delays into programme; monitor forecasts"},
                {"id": "R04", "description": "Utility conflicts during excavation",     "likelihood": "Low",    "consequence": "High",   "rating": "Medium", "mitigation": "Engage utility locators before breaking ground"},
                {"id": "R05", "description": "Resource availability",                   "likelihood": "Low",    "consequence": "Medium", "rating": "Low",    "mitigation": "Early subcontractor engagement and programme planning"}
            ],
        }),

        "risk_register" => json!({
            "type": "risk_table",
            "risks": [
                {"id": "R01", "description": "Ground conditions worse than anticipated", "likelihood": "Medium", "consequence": "High",   "rating": "High",   "mitigation": "Detailed geotechnical investigation"},
                {"id": "R02", "description": "Material cost escalation",                "likelihood": "Medium", "consequence": "Medium", "rating": "Medium", "mitigation": "Early procurement and contingency allocation"},
                {"id": "R03", "description": "Programme delays",                        "likelihood": "Medium", "consequence": "Medium", "rating": "Medium", "mitigation": "Detailed programme monitoring and float management"},
                {"id": "R04", "description": "Utility strikes",                        "likelihood": "Low",    "consequence": "High",   "rating": "Medium", "mitigation": "Utility location and permit to dig procedures"},
                {"id": "R05", "description": "Resource shortages",                     "likelihood": "Low",    "consequence": "Medium", "rating": "Low",    "mitigation": "Early subcontractor engagement"}
            ],
        }),

        "mitigation" => text_section(vec![
            "The following mitigation strategies have been identified to manage the risks outlined in the Risk Register.".to_string(),
            "Each mitigation measure will be owned by a nominated team member and tracked throughout the project.".to_string(),
            "Risk reviews will be conducted at each project milestone to update the register as the project evolves.".to_string(),
        ]),

        "residual_risk" => text_section(vec![
            "Following implementation of all identified mitigation strategies, the residual risk profile of the project is considered ACCEPTABLE.".to_string(),
            "The most significant residual risk remains ground conditions, which will be managed through an ongoing monitoring plan.".to_string(),
            "No risks have been assessed as requiring escalation to executive leadership at this stage.".to_string(),
        ]),

        "recommendations" => text_section(vec![
            format!("Based on the findings of this report, the following recommendations are made for {pname}:"),
            "1. Proceed to detailed design with the preferred option, subject to geotechnical confirmation.".to_string(),
            "2. Engage a quantity surveyor to confirm and refine cost estimates at detailed design stage.".to_string(),
            "3. Initiate resource consenting process in parallel with detailed design to minimise programme delays.".to_string(),
            "4. Establish a project governance structure including a project steering group and key stakeholder representatives.".to_string(),
        ]),

        "conclusion" => text_section(vec![
            format!("This report has assessed the feasibility of {pname} from technical, cost, and programme perspectives."),
            "The project is considered technically feasible and commercially viable subject to the recommendations outlined above.".to_string(),
            "Approval is sought to proceed to the next phase of project development.".to_string(),
        ]),

        "invitation" => text_section(vec![
            format!("{client} invites suitably qualified and experienced contractors to submit a tender for the {pname}."),
            "Tenders must be submitted in accordance with the instructions contained in this tender document.".to_string(),
            "All enquiries should be directed to the project team. Site visits can be arranged upon request.".to_string(),
        ]),

        "scope" => text_section(vec![
            format!("The scope of works for {pname} includes:"),
            project.description.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| {
                "Refer to project drawings and specifications for full scope of works.".to_string()
            }),
            "The Contractor shall supply all labour, materials, plant, and equipment necessary to complete the works.".to_string(),
        ]),

        "specifications" | "conditions" | "submission_requirements" | "pricing_schedule" => {
            let label = match section_id {
                "specifications" => "Technical Specifications",
                "conditions" => "Contract Conditions",
                "submission_requirements" => "Submission Requirements",
                _ => "Pricing Schedule",
            };
            text_section(vec![
                format!("{label} for {pname}."),
                "This section should be completed with the relevant contract or specification document."
                    .to_string(),
                "Refer to attached schedules and drawings for detailed requirements.".to_string(),
            ])
        }

        "regulatory_overview" => text_section(vec![
            format!("This report assesses compliance of {pname} with applicable New Zealand legislation, standards, and guidelines."),
            "Key regulatory instruments include the Building Act 2004, Resource Management Act 1991, Health and Safety at Work Act 2015, and the relevant New Zealand Standards (NZS) series.".to_string(),
        ]),

        "compliance_checklist" => json!({
            "type": "checklist",
            "items": [
                {"item": "Building consent obtained or applied for",       "status": "pending"},
                {"item": "Resource consent obtained or not required",      "status": "pending"},
                {"item": "Health & Safety plan prepared",                  "status": "pending"},
                {"item": "Engineer to the Contract appointed",             "status": "pending"},
                {"item": "NZS 3404 structural steel compliance confirmed", "status": "pending"},
                {"item": "NZS 3101 concrete compliance confirmed",         "status": "pending"},
                {"item": "Utility notifications submitted",                "status": "pending"},
                {"item": "Environmental management plan prepared",         "status": "pending"}
            ],
        }),

        "code_adherence" | "certifications" | "approval_pathway" => text_section(vec![
            format!(
                "This section documents {} requirements for {pname}.",
                title_case(&section_id.replace('_', " "))
            ),
            "Detailed compliance documentation should be appended to this report.".to_string(),
        ]),

        "civil" | "structural" | "architectural" | "mechanical" | "electrical" | "plumbing"
        | "external" => {
            let keywords: &[&str] = match section_id {
                "civil" => &["civil", "earthwork", "drainage", "roading", "pavement"],
                "structural" => &["structural", "concrete", "steel", "foundation", "piling"],
                "architectural" => &["architectural", "cladding", "roofing", "joinery", "fitout"],
                "mechanical" => &["mechanical", "hvac", "ventilation", "fire", "sprinkler"],
                "electrical" => &["electrical", "lighting", "switchboard", "data", "power"],
                "plumbing" => &["plumbing", "drainage", "sanitary", "water supply"],
                _ => &["external", "landscaping", "paving", "fencing", "carpark"],
            };
            let items = filter_category(estimate_items, keywords);
            let trade_name = title_case(&section_id.replace('_', " "));
            json!({
                "type": "estimate_table",
                "label": format!("{trade_name} — estimate items matching this trade"),
                "items": est_rows(&items),
                "total": round_to(sum_amounts(&items), 2),
            })
        }

        "labour_summary" => {
            let items = filter_category(estimate_items, &["labour", "labor", "subcontract"]);
            estimate_table(&items)
        }

        "method_statement" | "safety_plan" | "quality_control" | "site_layout"
        | "work_sequence" => {
            let label = match section_id {
                "method_statement" => "Method Statement",
                "safety_plan" => "Health & Safety Plan",
                "quality_control" => "Quality Control Measures",
                "site_layout" => "Site Layout Plan",
                _ => "Construction Work Sequence",
            };
            text_section(vec![
                format!("{label} for {pname}."),
                "This section should be completed with the relevant method statement, safety plan, or quality document.".to_string(),
            ])
        }

        _ => text_section(vec![format!(
            "Content for section '{section_id}' for {pname}."
        )]),
    }
}
