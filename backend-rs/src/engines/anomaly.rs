use std::collections::HashMap;

use serde_json::{Value, json};

use crate::util::{round_to, title_case};

#[derive(Debug, Clone)]
pub struct Baseline {
    pub mean: f64,
    pub std: f64,
    pub unit: String,
    /// Observation count, kept for the report payload.
    #[allow(dead_code)]
    pub n: Option<usize>,
}

fn default_baselines() -> HashMap<String, Baseline> {
    let seed: &[(&str, f64, f64, &str)] = &[
        ("conc_20mpa", 320.0, 28.0, "m³"),
        ("conc_25mpa", 345.0, 30.0, "m³"),
        ("conc_30mpa", 375.0, 33.0, "m³"),
        ("steel_rebar_16mm", 3.20, 0.40, "kg"),
        ("timber_pine_rg15", 1850.0, 180.0, "m³"),
        ("aggregate_gap20", 42.0, 5.0, "t"),
        ("labour_civil_foreman", 95.0, 10.0, "hr"),
        ("labour_civil_operator", 75.0, 8.0, "hr"),
        ("labour_civil_labourer", 48.0, 6.0, "hr"),
        ("labour_concrete_finisher", 72.0, 8.0, "hr"),
        ("plant_excavator_20t", 185.0, 20.0, "hr"),
        ("plant_dumper_6t", 95.0, 12.0, "hr"),
        ("plant_roller_10t", 85.0, 10.0, "hr"),
    ];

    seed.iter()
        .map(|(id, mean, std, unit)| {
            (
                (*id).to_string(),
                Baseline {
                    mean: *mean,
                    std: *std,
                    unit: (*unit).to_string(),
                    n: None,
                },
            )
        })
        .collect()
}

/// Rates kept per item for the rolling baseline.
pub const MAX_HISTORY: usize = 500;

pub struct AnomalyEngine {
    pub z_threshold: f64,
    baselines: HashMap<String, Baseline>,
    history: HashMap<String, Vec<f64>>,
}

impl AnomalyEngine {
    pub fn new(z_threshold: f64) -> Self {
        Self {
            z_threshold,
            baselines: default_baselines(),
            history: HashMap::new(),
        }
    }

    /// Feed observed unit rates into the running history. Only the most recent `MAX_HISTORY`
    /// rates per item are kept, so the baseline follows current prices and memory stays bounded.
    pub fn record_rates(&mut self, rates: &[(String, f64)]) {
        for (item_id, rate) in rates {
            let history = self.history.entry(item_id.clone()).or_default();
            history.push(*rate);
            if history.len() > MAX_HISTORY {
                let excess = history.len() - MAX_HISTORY;
                history.drain(..excess);
            }
            self.update_baseline(item_id);
        }
    }

    /// Update running mean/std from observed history (Welford-style, matching
    /// the Python implementation's sample variance).
    fn update_baseline(&mut self, item_id: &str) {
        let obs = match self.history.get(item_id) {
            Some(obs) if obs.len() >= 3 => obs.clone(),
            _ => return,
        };

        let n = obs.len();
        let mean = obs.iter().sum::<f64>() / n as f64;
        let variance = obs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
        let std = if variance > 0.0 { variance.sqrt() } else { 1.0 };

        let unit = self
            .baselines
            .get(item_id)
            .map(|b| b.unit.clone())
            .unwrap_or_default();

        self.baselines.insert(
            item_id.to_string(),
            Baseline {
                mean,
                std,
                unit,
                n: Some(n),
            },
        );
    }

    pub fn analyse(&self, line_items: &[(String, f64)]) -> Value {
        let mut flags: Vec<Value> = Vec::new();
        let mut clean: Vec<Value> = Vec::new();

        for (item_id, rate) in line_items {
            let Some(baseline) = self.baselines.get(item_id) else {
                clean.push(json!({
                    "item_id": item_id,
                    "rate": rate,
                    "status": "no_baseline",
                }));
                continue;
            };

            let mean = baseline.mean;
            let std = if baseline.std == 0.0 {
                1.0
            } else {
                baseline.std
            };
            let z = (rate - mean) / std;
            let pct_diff = round_to((rate - mean) / mean * 100.0, 1);
            let is_anomaly = z.abs() >= self.z_threshold;

            let entry = json!({
                "item_id": item_id,
                "rate": rate,
                "baseline_mean": round_to(mean, 2),
                "baseline_std": round_to(std, 2),
                "z_score": round_to(z, 2),
                "pct_diff": pct_diff,
                "unit": baseline.unit,
                "direction": if z > 0.0 { "high" } else { "low" },
                "status": if is_anomaly { "anomaly" } else { "normal" },
                "message": message(item_id, *rate, mean, pct_diff, z),
            });

            if is_anomaly {
                flags.push(entry);
            } else {
                clean.push(entry);
            }
        }

        flags.sort_by(|a, b| {
            let az = a["z_score"].as_f64().unwrap_or(0.0).abs();
            let bz = b["z_score"].as_f64().unwrap_or(0.0).abs();
            bz.partial_cmp(&az).unwrap_or(std::cmp::Ordering::Equal)
        });

        let anomaly_count = flags.len();
        json!({
            "total_items": line_items.len(),
            "anomaly_count": anomaly_count,
            "z_threshold": self.z_threshold,
            "anomalies": flags,
            "normal_items": clean,
            "summary": summary(anomaly_count, line_items.len(), self.z_threshold),
            "ai_insights": Value::Null,
        })
    }
}

fn message(item_id: &str, rate: f64, mean: f64, pct_diff: f64, z: f64) -> String {
    let direction = if z > 0.0 { "above" } else { "below" };
    format!(
        "{} rate of ${rate:.2} is {:.0}% {direction} the historical average (${mean:.2}), Z={z:+.1}σ.",
        title_case(&item_id.replace('_', " ")),
        pct_diff.abs()
    )
}

fn summary(anomaly_count: usize, total: usize, z_threshold: f64) -> String {
    if anomaly_count == 0 {
        return format!("All {total} line items are within normal range.");
    }
    format!(
        "{anomaly_count} of {total} items flagged as potential anomalies (>{z_threshold}σ from historical rates). Review before submission."
    )
}
