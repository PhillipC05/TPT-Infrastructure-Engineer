use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::config::AiConfig;

const SYSTEM_PROMPTS: &[(&str, &str)] = &[
    (
        "engineering_assistant",
        "You are an expert civil and infrastructure engineer assistant. Provide precise, technically accurate guidance. Cite AS/NZS standards where applicable. Be concise and practical.",
    ),
    (
        "cost_estimation",
        "You are an expert infrastructure cost estimator. Provide detailed breakdowns, unit rates, and contingency recommendations based on current NZ/AU market rates.",
    ),
    (
        "compliance_check",
        "You are a compliance specialist for civil infrastructure. Assess designs against AS/NZS standards and return clear pass/fail determinations with remediation steps.",
    ),
    (
        "procurement",
        "You are an infrastructure procurement specialist. Help draft purchase orders, evaluate suppliers, and flag supply-chain risks for NZ infrastructure projects.",
    ),
];

fn system_prompt(template: &str) -> &'static str {
    SYSTEM_PROMPTS
        .iter()
        .find(|(name, _)| *name == template)
        .map(|(_, prompt)| *prompt)
        .unwrap_or(SYSTEM_PROMPTS[0].1)
}

pub struct AiEngine {
    pub config: AiConfig,
}

impl AiEngine {
    pub fn new(config: AiConfig) -> Self {
        Self { config }
    }

    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    pub fn status_json(&self) -> Value {
        json!({
            "enabled": self.config.enabled,
            "provider": if self.config.provider.is_empty() { Value::Null } else { json!(self.config.provider) },
            "provider_label": if self.config.provider.is_empty() { Value::Null } else { json!(self.config.provider_label()) },
            "model": if self.config.enabled { json!(self.config.effective_model()) } else { Value::Null },
            "legacy_enabled": self.config.legacy_enabled && !self.config.api_url.is_empty(),
        })
    }

    /// Generate a completion through the configured multi-provider AI engine.
    pub async fn generate(&self, prompt: &str, template: &str) -> Result<String, String> {
        if !self.is_enabled() {
            return Err(
                "No AI provider configured. Set AI_PROVIDER and AI_API_KEY in .env.".to_string(),
            );
        }

        let system = system_prompt(template);
        match self.config.provider.as_str() {
            "anthropic" => {
                let model = if self.config.effective_model().is_empty() {
                    "claude-sonnet-4-6".to_string()
                } else {
                    self.config.effective_model()
                };
                let body = json!({
                    "model": model,
                    "max_tokens": 2048,
                    "system": system,
                    "messages": [{"role": "user", "content": prompt}],
                });
                let headers = vec![
                    ("x-api-key".to_string(), self.config.api_key.clone()),
                    ("anthropic-version".to_string(), "2023-06-01".to_string()),
                ];
                let response = curl_post(
                    "https://api.anthropic.com/v1/messages",
                    &headers,
                    &body,
                    Duration::from_secs(30),
                )
                .await?;
                response
                    .get("content")
                    .and_then(Value::as_array)
                    .and_then(|items| items.first())
                    .and_then(|item| item.get("text"))
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
                    .ok_or_else(|| "Unexpected response from Anthropic".to_string())
            }
            "grok" => {
                let model = if self.config.effective_model().is_empty() {
                    "grok-3".to_string()
                } else {
                    self.config.effective_model()
                };
                openai_compat(
                    "https://api.x.ai/v1",
                    &self.config.api_key,
                    &model,
                    system,
                    prompt,
                    &[],
                )
                .await
            }
            "openrouter" => {
                let model = if self.config.effective_model().is_empty() {
                    "anthropic/claude-sonnet-4-6".to_string()
                } else {
                    self.config.effective_model()
                };
                openai_compat(
                    "https://openrouter.ai/api/v1",
                    &self.config.api_key,
                    &model,
                    system,
                    prompt,
                    &[
                        (
                            "HTTP-Referer".to_string(),
                            "https://tptengineer.com".to_string(),
                        ),
                        (
                            "X-Title".to_string(),
                            "TPT Infrastructure Engineer".to_string(),
                        ),
                    ],
                )
                .await
            }
            other => Err(format!(
                "Unknown AI provider: {other:?}. Use 'anthropic', 'grok', or 'openrouter'."
            )),
        }
    }

    /// Legacy OpenAI-compatible path used by the rule-based assistant.
    pub async fn legacy_chat(&self, question: &str) -> Result<String, String> {
        let base = self.config.api_url.trim_end_matches('/');
        let body = json!({
            "model": if self.config.model.is_empty() { "llama3".to_string() } else { self.config.model.clone() },
            "messages": [
                {"role": "system", "content": "You are an expert civil and structural engineer specialising in AS/NZS standards. Answer concisely with specific values, unit references, and standard citations."},
                {"role": "user", "content": question},
            ],
            "temperature": 0.2,
        });
        let headers = if self.config.api_key.is_empty() {
            vec![]
        } else {
            vec![(
                "Authorization".to_string(),
                format!("Bearer {}", self.config.api_key),
            )]
        };
        let response = curl_post(
            &format!("{base}/chat/completions"),
            &headers,
            &body,
            Duration::from_secs(15),
        )
        .await?;
        response
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| item.get("message"))
            .and_then(|message| message.get("content"))
            .and_then(Value::as_str)
            .map(|s| s.to_string())
            .ok_or_else(|| "Unexpected response from AI endpoint".to_string())
    }
}

async fn openai_compat(
    base_url: &str,
    api_key: &str,
    model: &str,
    system: &str,
    prompt: &str,
    extra_headers: &[(String, String)],
) -> Result<String, String> {
    let body = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt},
        ],
        "max_tokens": 2048,
    });

    let mut headers = vec![("Authorization".to_string(), format!("Bearer {api_key}"))];
    headers.extend(extra_headers.iter().cloned());

    let response = curl_post(
        &format!("{base_url}/chat/completions"),
        &headers,
        &body,
        Duration::from_secs(30),
    )
    .await?;

    response
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|item| item.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .ok_or_else(|| "Unexpected response from AI endpoint".to_string())
}

/// POST JSON using the system `curl`. Secrets are passed through a temporary
/// config file (`-K`) so they never appear on the process command line.
async fn curl_post(
    url: &str,
    headers: &[(String, String)],
    body: &Value,
    timeout: Duration,
) -> Result<Value, String> {
    let dir = std::env::temp_dir();
    let nonce = format!(
        "tpt-ai-{}-{}",
        std::process::id(),
        fastrand::u64(1..u64::MAX)
    );
    let config_path: PathBuf = dir.join(format!("{nonce}.cfg"));
    let body_path: PathBuf = dir.join(format!("{nonce}.json"));

    let body_text = body.to_string();
    tokio::fs::write(&body_path, body_text.as_bytes())
        .await
        .map_err(|e| format!("failed to stage AI request: {e}"))?;

    let mut config = String::new();
    config.push_str(&format!("url = \"{}\"\n", escape_config(url)));
    config.push_str("request = \"POST\"\n");
    config.push_str("header = \"Content-Type: application/json\"\n");
    for (name, value) in headers {
        config.push_str(&format!(
            "header = \"{}: {}\"\n",
            escape_config(name),
            escape_config(value)
        ));
    }
    config.push_str("silent\nshow-error\nfail-with-body\n");

    tokio::fs::write(&config_path, config.as_bytes())
        .await
        .map_err(|e| format!("failed to stage AI request: {e}"))?;

    let result = tokio::process::Command::new("curl")
        .arg("--max-time")
        .arg(timeout.as_secs().to_string())
        .arg("--config")
        .arg(&config_path)
        .arg("--data-binary")
        .arg(format!("@{}", body_path.display()))
        .output()
        .await;

    let _ = tokio::fs::remove_file(&config_path).await;
    let _ = tokio::fs::remove_file(&body_path).await;

    let output = result.map_err(|e| format!("curl unavailable: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("AI request failed: {detail}"));
    }

    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str::<Value>(&text).map_err(|e| format!("invalid AI response: {e}"))
}

fn escape_config(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}
