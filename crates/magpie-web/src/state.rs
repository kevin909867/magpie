use std::sync::Arc;

use anyhow::Context;
use magpie_auth::DataKey;
use magpie_core::Config;
use magpie_search::Engine;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock};

const UNLOCK_MAX_FAILURES: u32 = 5;
const UNLOCK_LOCKOUT_MS: i64 = 15 * 60 * 1000;

#[derive(Debug, Default)]
struct UnlockThrottle {
    failures: u32,
    locked_until: i64,
}

impl UnlockThrottle {
    fn blocked(&self, now: i64) -> bool {
        self.locked_until > now
    }

    fn record_failure(&mut self, now: i64) {
        self.failures += 1;
        if self.failures >= UNLOCK_MAX_FAILURES {
            self.locked_until = now + UNLOCK_LOCKOUT_MS;
            self.failures = 0;
        }
    }

    fn reset(&mut self) {
        self.failures = 0;
        self.locked_until = 0;
    }
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub pool: SqlitePool,
    pub search: Arc<Engine>,
    key: Arc<RwLock<Option<Arc<DataKey>>>>,
    unlock: Arc<Mutex<UnlockThrottle>>,
    pub setup_token: Option<Arc<String>>,
    pub keyring_present: bool,
    pub started_at: i64,
}

impl AppState {
    pub fn new(
        config: Config,
        pool: SqlitePool,
        setup_token: Option<String>,
        keyring_present: bool,
    ) -> anyhow::Result<Self> {
        let search = Engine::new().context("building the search provider client")?;
        Ok(Self {
            config: Arc::new(config),
            pool,
            search: Arc::new(search),
            key: Arc::new(RwLock::new(None)),
            unlock: Arc::new(Mutex::new(UnlockThrottle::default())),
            setup_token: setup_token.map(Arc::new),
            keyring_present,
            started_at: magpie_core::time::now_ms(),
        })
    }

    pub async fn unlock_with(&self, key: DataKey) {
        *self.key.write().await = Some(Arc::new(key));
    }

    pub async fn lock(&self) {
        *self.key.write().await = None;
    }

    pub async fn is_unlocked(&self) -> bool {
        self.key.read().await.is_some()
    }

    pub async fn unlock_is_locked(&self, now: i64) -> bool {
        self.unlock.lock().await.blocked(now)
    }

    pub async fn record_unlock_failure(&self, now: i64) {
        self.unlock.lock().await.record_failure(now);
    }

    pub async fn clear_unlock_failures(&self) {
        self.unlock.lock().await.reset();
    }

    pub async fn data_key(&self) -> Option<Arc<DataKey>> {
        self.key.read().await.clone()
    }

    /// True when a keyring exists but has not been unlocked since boot.
    /// The file is checked live: setup can create a keyring after the process
    /// started, and the lock button must take effect immediately.
    pub async fn needs_unlock(&self) -> bool {
        self.config.keyring_path().exists() && !self.is_unlocked().await
    }

    pub fn uptime_seconds(&self) -> i64 {
        (magpie_core::time::now_ms() - self.started_at) / 1000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_throttle_locks_after_five_failures() {
        let mut throttle = UnlockThrottle::default();
        for _ in 0..4 {
            throttle.record_failure(1_000);
            assert!(!throttle.blocked(1_000));
        }
        throttle.record_failure(1_000);
        assert!(throttle.blocked(1_000));
        assert!(!throttle.blocked(1_000 + UNLOCK_LOCKOUT_MS + 1));
    }

    #[test]
    fn unlock_throttle_resets_on_success() {
        let mut throttle = UnlockThrottle::default();
        throttle.record_failure(1_000);
        throttle.reset();
        for _ in 0..4 {
            throttle.record_failure(2_000);
        }
        assert!(!throttle.blocked(2_000));
    }
}
