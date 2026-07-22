use std::collections::HashMap;
use std::sync::Mutex;

pub trait Clock: Send + Sync {
    fn now(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs())
    }
}

pub trait ProviderCooldown: Send + Sync {
    fn is_cooling_down(&self, provider: &str, now: u64) -> bool;
    fn record_failure(&self, provider: &str, now: u64, duration: u64);
}

#[derive(Default)]
pub struct InMemoryProviderCooldown {
    until: Mutex<HashMap<String, u64>>,
}

impl ProviderCooldown for InMemoryProviderCooldown {
    fn is_cooling_down(&self, provider: &str, now: u64) -> bool {
        self.until.lock().unwrap().get(provider).is_some_and(|until| *until > now)
    }

    fn record_failure(&self, provider: &str, now: u64, duration: u64) {
        self.until.lock().unwrap().insert(provider.to_string(), now.saturating_add(duration));
    }
}
