use std::env;
use std::path::PathBuf;

use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct AiConfig {
    pub enabled: bool,
    pub provider: String,
    pub api_key: String,
    pub model: String,
    pub api_url: String,
    pub legacy_enabled: bool,
}

impl AiConfig {
    pub fn from_env() -> Self {
        let provider = env::var("AI_PROVIDER")
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let api_key = env::var("AI_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
        let model = env::var("AI_MODEL").unwrap_or_default().trim().to_string();
        let api_url = env::var("AI_API_URL")
            .unwrap_or_default()
            .trim()
            .to_string();
        let enabled = !provider.is_empty() && !api_key.is_empty();
        let legacy_enabled = env::var("AI_ENABLED")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        Self {
            enabled,
            provider,
            api_key,
            model,
            api_url,
            legacy_enabled,
        }
    }

    pub fn provider_label(&self) -> String {
        match self.provider.as_str() {
            "anthropic" => "Anthropic (Claude)".to_string(),
            "grok" => "xAI (Grok)".to_string(),
            "openrouter" => "OpenRouter".to_string(),
            other => other.to_string(),
        }
    }

    pub fn effective_model(&self) -> String {
        if !self.model.is_empty() {
            return self.model.clone();
        }
        match self.provider.as_str() {
            "anthropic" => "claude-sonnet-4-6".to_string(),
            "grok" => "grok-3".to_string(),
            "openrouter" => "anthropic/claude-sonnet-4-6".to_string(),
            _ => String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub secret_key: String,
    pub token_expire_minutes: i64,
    pub cors_origins: Vec<String>,
    pub allowed_hosts: Vec<String>,
    /// Proxies whose `X-Forwarded-For` is believed (`TRUSTED_PROXIES`). Empty means none.
    pub trusted_proxies: Vec<crate::client_ip::Cidr>,
    pub upload_dir: PathBuf,
    pub testing: bool,
    pub ai: AiConfig,
}

fn split_env(name: &str, default: &str) -> Vec<String> {
    env::var(name)
        .unwrap_or_else(|_| default.to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

impl Config {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        let secret_key = env::var("SECRET_KEY").unwrap_or_default();
        let testing = env::var("TESTING")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        // A random key per start would silently log every user out on restart, and would make
        // tokens unverifiable across instances. Only the test server may run without one.
        let secret_key = if secret_key.trim().is_empty() {
            if !testing {
                panic!("SECRET_KEY must be set. Generate one with: openssl rand -hex 32");
            }
            tracing::warn!("SECRET_KEY not set; using a temporary key because TESTING=true");
            format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
        } else {
            secret_key
        };

        let token_expire_minutes = env::var("TPT_TOKEN_EXPIRE_MINUTES")
            .or_else(|_| env::var("ACCESS_TOKEN_EXPIRE_MINUTES"))
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(480);

        let upload_dir = env::var("STORAGE_LOCAL_PATH")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("uploads"));

        Self {
            database_url: env::var("DATABASE_URL").unwrap_or_else(|_| {
                "postgresql://postgres:postgres@localhost/tpt_infrastructure".to_string()
            }),
            secret_key,
            token_expire_minutes,
            cors_origins: split_env(
                "CORS_ORIGINS",
                "http://localhost:5173,http://localhost:3000",
            ),
            allowed_hosts: split_env("ALLOWED_HOSTS", "localhost,127.0.0.1"),
            trusted_proxies: crate::client_ip::parse_trusted(
                &env::var("TRUSTED_PROXIES").unwrap_or_default(),
            ),
            upload_dir,
            testing: env::var("TESTING")
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            ai: AiConfig::from_env(),
        }
    }
}
