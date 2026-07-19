pub mod producer;

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use dashmap::DashMap;
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;
use tracing::{debug, warn};

use self::producer::{Producer, ProducerRegistry, TopicPolicy};

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug)]
pub struct DataMessage {
    pub topic: String,
    pub payload: Value,
    pub timestamp: i64,
}

pub(crate) struct TopicState {
    pub value: Option<Value>,
    pub last_publish: Option<Instant>,
    pub ttl_ms: u64,
    pub in_flight: bool,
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
    pub registry: Arc<ProducerRegistry>,
    app_handle: AppHandle,
}

impl DataHub {
    pub fn new(app_handle: AppHandle) -> Self {
        let inner = Arc::new(Inner {
            topics: DashMap::new(),
            subscriptions: DashMap::new(),
        });
        let registry = Arc::new(ProducerRegistry::new(inner.clone()));

        let hub = Self {
            inner: inner.clone(),
            registry: registry.clone(),
            app_handle,
        };

        hub.start_scheduler(inner, registry);
        hub
    }

    pub async fn register_producer(&self, id: &str, producer: Arc<dyn Producer>) {
        self.registry.register(id, producer).await;
    }

    pub fn set_policy(&self, topic: &str, policy: TopicPolicy) {
        self.registry.set_policy(topic, policy);
    }

    pub fn set_pattern_policy(&self, pattern: &str, policy: TopicPolicy) {
        self.registry.set_pattern_policy(pattern, policy);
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

    fn start_scheduler(&self, inner: Arc<Inner>, registry: Arc<ProducerRegistry>) {
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            loop {
                interval.tick().await;
                registry.scheduler_tick().await;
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
