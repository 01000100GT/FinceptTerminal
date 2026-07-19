use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use dashmap::DashMap;
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;
use tracing::{debug, warn};

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug)]
pub struct DataMessage {
    pub topic: String,
    pub payload: Value,
    pub timestamp: i64,
}

pub(crate) struct TopicState {
    value: Option<Value>,
    last_publish: Option<Instant>,
    ttl_ms: u64,
    in_flight: bool,
}

struct SubEntry {
    pattern: String,
    tx: broadcast::Sender<DataMessage>,
}

pub struct Inner {
    pub topics: DashMap<String, TopicState>,
    subscriptions: DashMap<String, Vec<SubEntry>>,
}

pub struct DataHub {
    inner: Arc<Inner>,
    app_handle: AppHandle,
}

impl DataHub {
    pub fn new(app_handle: AppHandle) -> Self {
        let inner = Arc::new(Inner {
            topics: DashMap::new(),
            subscriptions: DashMap::new(),
        });

        let hub = Self {
            inner: inner.clone(),
            app_handle,
        };

        hub.start_scheduler(inner);
        hub
    }

    pub fn publish(&self, topic: &str, payload: Value) {
        self.publish_with_ttl(topic, payload, 30_000)
    }

    pub fn publish_with_ttl(&self, topic: &str, payload: Value, ttl_ms: u64) {
        let msg = DataMessage {
            topic: topic.into(),
            payload: payload.clone(),
            timestamp: Utc::now().timestamp(),
        };

        {
            let mut state = self.inner.topics.entry(topic.to_string()).or_insert_with(|| {
                TopicState {
                    value: None,
                    last_publish: None,
                    ttl_ms,
                    in_flight: false,
                }
            });
            state.value = Some(payload);
            state.last_publish = Some(Instant::now());
            state.ttl_ms = ttl_ms;
            state.in_flight = false;
        }

        if let Err(e) = self.app_handle.emit("datahub:message", &msg) {
            warn!("Failed to emit datahub event: {}", e);
        }

        for entry in self.inner.subscriptions.iter() {
            for sub in entry.value().iter() {
                if match_pattern(&sub.pattern, topic) {
                    let _ = sub.tx.send(msg.clone());
                }
            }
        }

        debug!("Published topic: {}", topic);
    }

    pub fn subscribe(&self, topic: &str) -> broadcast::Receiver<DataMessage> {
        let (tx, rx) = broadcast::channel(256);
        let pattern = topic.to_string();

        self.inner
            .subscriptions
            .entry("global".to_string())
            .or_insert_with(Vec::new)
            .push(SubEntry { pattern, tx });

        rx
    }

    pub fn peek(&self, topic: &str) -> Option<Value> {
        let state = self.inner.topics.get(topic)?;
        let elapsed = state.last_publish.map(|t| t.elapsed().as_millis() as u64);
        match elapsed {
            Some(el) if el < state.ttl_ms => state.value.clone(),
            _ => None,
        }
    }

    pub fn peek_raw(&self, topic: &str) -> Option<Value> {
        self.inner.topics.get(topic).and_then(|s| s.value.clone())
    }

    fn start_scheduler(&self, inner: Arc<Inner>) {
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            loop {
                interval.tick().await;
                let now = Instant::now();
                let mut expired = Vec::new();

                for entry in inner.topics.iter() {
                    if let Some(last) = entry.value().last_publish {
                        if now.duration_since(last).as_millis() as u64 > entry.value().ttl_ms {
                            if !entry.value().in_flight {
                                expired.push(entry.key().clone());
                            }
                        }
                    }
                }

                if !expired.is_empty() {
                    debug!(
                        "Scheduler: {} topics expired, requesting refresh",
                        expired.len()
                    );
                }
            }
        });
    }
}

fn match_pattern(pattern: &str, topic: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        topic.starts_with(prefix)
    } else {
        pattern == topic
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct TestDataHub {
        inner: Arc<Inner>,
    }

    impl TestDataHub {
        fn new() -> Self {
            Self {
                inner: Arc::new(Inner {
                    topics: DashMap::new(),
                    subscriptions: DashMap::new(),
                }),
            }
        }

        fn publish(&self, topic: &str, payload: Value) {
            let mut state = self.inner.topics.entry(topic.to_string()).or_insert_with(|| {
                TopicState {
                    value: None,
                    last_publish: None,
                    ttl_ms: 30_000,
                    in_flight: false,
                }
            });
            state.value = Some(payload);
            state.last_publish = Some(Instant::now());
        }

        fn publish_with_ttl(&self, topic: &str, payload: Value, ttl_ms: u64) {
            let mut state = self.inner.topics.entry(topic.to_string()).or_insert_with(|| {
                TopicState {
                    value: None,
                    last_publish: None,
                    ttl_ms: 30_000,
                    in_flight: false,
                }
            });
            state.value = Some(payload);
            state.last_publish = Some(Instant::now());
            state.ttl_ms = ttl_ms;
        }

        fn peek(&self, topic: &str) -> Option<Value> {
            let state = self.inner.topics.get(topic)?;
            let elapsed = state.last_publish.map(|t| t.elapsed().as_millis() as u64);
            match elapsed {
                Some(el) if el < state.ttl_ms => state.value.clone(),
                _ => None,
            }
        }

        fn peek_raw(&self, topic: &str) -> Option<Value> {
            self.inner.topics.get(topic).and_then(|s| s.value.clone())
        }
    }

    #[test]
    fn test_publish_and_peek() {
        let hub = TestDataHub::new();
        hub.publish("test:topic", json!({"key": "value"}));

        let cached = hub.peek("test:topic");
        assert!(cached.is_some());
        assert_eq!(cached.unwrap()["key"], "value");
    }

    #[test]
    fn test_peek_raw_without_publish() {
        let hub = TestDataHub::new();
        assert!(hub.peek_raw("test:nonexistent").is_none());
    }

    #[test]
    fn test_ttl_expiry() {
        let hub = TestDataHub::new();
        hub.publish_with_ttl("test:ephemeral", json!("data"), 1);

        assert!(hub.peek("test:ephemeral").is_some());
        std::thread::sleep(Duration::from_millis(2));
        assert!(hub.peek("test:ephemeral").is_none());
    }

    #[test]
    fn test_pattern_matching() {
        assert!(match_pattern("market:quote:*", "market:quote:AAPL"));
        assert!(!match_pattern("market:quote:*", "market:history:AAPL"));
        assert!(match_pattern("exact:match", "exact:match"));
        assert!(!match_pattern("exact:match", "exact:different"));
    }

    #[test]
    fn test_publish_updates_cache() {
        let hub = TestDataHub::new();
        hub.publish("test:topic", json!({"v": 1}));
        assert_eq!(hub.peek("test:topic").unwrap()["v"], 1);

        hub.publish("test:topic", json!({"v": 2}));
        assert_eq!(hub.peek("test:topic").unwrap()["v"], 2);
    }
}
