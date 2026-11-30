use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sqlx::PgPool;
use uuid::Uuid;

use crate::config::Config;
use crate::engines::ai::AiEngine;
use crate::engines::anomaly::AnomalyEngine;
use crate::ws::WsManager;

pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub ws: WsManager,
    /// One baseline per organisation, so one tenant's prices never shape another's flags.
    pub anomaly: Mutex<HashMap<Uuid, AnomalyEngine>>,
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
            anomaly: Mutex::new(HashMap::new()),
            ai,
            rate: RateLimiter::new(),
        }
    }
}

/// Above this many tracked keys, expired windows are dropped on the next check.
const MAX_TRACKED_KEYS: usize = 4096;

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
        let window = Duration::from_secs(60);
        // A poisoned lock only means another request panicked mid-update. The counts are still
        // usable, so carry on rather than failing every later request.
        let mut buckets = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Without this the map grows by one entry per client address, forever. Drop the expired
        // windows once the map is large; a client that comes back simply starts a new window.
        if buckets.len() >= MAX_TRACKED_KEYS {
            buckets.retain(|_, b| now.duration_since(b.start) < window);
        }
        let bucket = buckets
            .entry(key.to_string())
            .or_insert_with(|| RateBucket {
                start: now,
                count: 0,
            });

        if now.duration_since(bucket.start) >= window {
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
