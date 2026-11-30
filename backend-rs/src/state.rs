use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::config::Config;
use crate::engines::ai::AiEngine;
use crate::engines::anomaly::AnomalyEngine;
use crate::ws::WsManager;

pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub ws: WsManager,
    pub anomaly: Mutex<AnomalyEngine>,
    pub ai: AiEngine,
    pub rate: RateLimiter,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config) -> Self {
        let ai = AiEngine::new(config.ai.clone());
        Self {
            pool,
            config,
            ws: WsManager::new(),
            anomaly: Mutex::new(AnomalyEngine::new(2.0)),
            ai,
            rate: RateLimiter::new(),
        }
    }
}

struct RateBucket {
    start: Instant,
    count: u32,
}

pub struct RateLimiter {
    buckets: Mutex<HashMap<String, RateBucket>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Returns `true` when the request is allowed.
    pub fn check(&self, key: &str, limit: u32) -> bool {
        let now = Instant::now();
        let mut buckets = self.buckets.lock().unwrap();
        let bucket = buckets
            .entry(key.to_string())
            .or_insert_with(|| RateBucket {
                start: now,
                count: 0,
            });

        if now.duration_since(bucket.start) >= Duration::from_secs(60) {
            bucket.start = now;
            bucket.count = 0;
        }

        if bucket.count >= limit {
            return false;
        }
        bucket.count += 1;
        true
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}
