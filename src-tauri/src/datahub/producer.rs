use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use dashmap::DashMap;
use serde_json::Value;
use tokio::sync::RwLock;
use tracing::debug;

use super::{DataHub, Inner as DataHubInner, TopicState};

#[derive(Debug, Clone)]
pub struct TopicPolicy {
    pub ttl_ms: u64,
    pub min_interval_ms: u64,
    pub refresh_timeout_ms: u64,
    pub push_only: bool,
    pub pause_when_inactive: bool,
}

impl Default for TopicPolicy {
    fn default() -> Self {
        Self {
            ttl_ms: 30_000,
            min_interval_ms: 5_000,
            refresh_timeout_ms: 30_000,
            push_only: false,
            pause_when_inactive: false,
        }
    }
}

#[async_trait]
pub trait Producer: Send + Sync {
    fn topic_patterns(&self) -> Vec<String>;
    async fn refresh(&self, topics: &[String]);
    fn max_requests_per_sec(&self) -> u32 {
        10
    }
}

pub struct ProducerRegistry {
    inner: Arc<DataHubInner>,
    producers: RwLock<Vec<ProducerEntry>>,
    policies: DashMap<String, TopicPolicy>,
    pattern_policies: DashMap<String, TopicPolicy>,
    last_refresh: DashMap<String, Instant>,
    coalesce_queue: DashMap<String, Vec<String>>,
}

struct ProducerEntry {
    id: String,
    patterns: Vec<String>,
    producer: Arc<dyn Producer>,
}

impl ProducerRegistry {
    pub fn new(inner: Arc<DataHubInner>) -> Self {
        Self {
            inner,
            producers: RwLock::new(Vec::new()),
            policies: DashMap::new(),
            pattern_policies: DashMap::new(),
            last_refresh: DashMap::new(),
            coalesce_queue: DashMap::new(),
        }
    }

    pub fn request_refresh(&self, topic: &str) {
        let id = if let Some(producer) = self.find_producer(topic) {
            producer.topic_patterns().first().cloned().unwrap_or_default()
        } else {
            "unregistered".to_string()
        };
        self.coalesce_queue
            .entry(id)
            .or_insert_with(Vec::new)
            .push(topic.to_string());
    }

    pub fn flush_coalesced(&self) {
        let batches: Vec<(String, Vec<String>)> = self.coalesce_queue
            .iter()
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect();
        self.coalesce_queue.clear();

        for (id, topics) in batches {
            if let Some(producer) = self.find_producer(&topics[0]) {
                let p = producer.clone();
                let t = topics.clone();
                tokio::spawn(async move {
                    p.refresh(&t).await;
                });
                debug!("Coalesced dispatch: {} topics to {}", topics.len(), id);
            }
        }
    }

    pub async fn register(&self, id: &str, producer: Arc<dyn Producer>) {
        let patterns = producer.topic_patterns();
        let mut guard = self.producers.write().await;
        guard.retain(|e| e.id != id);
        guard.push(ProducerEntry {
            id: id.to_string(),
            patterns,
            producer,
        });
    }

    pub async fn unregister(&self, id: &str) {
        let mut guard = self.producers.write().await;
        guard.retain(|e| e.id != id);
    }

    pub fn set_policy(&self, topic: &str, policy: TopicPolicy) {
        self.policies.insert(topic.to_string(), policy);
    }

    pub fn set_pattern_policy(&self, pattern: &str, policy: TopicPolicy) {
        self.pattern_policies.insert(pattern.to_string(), policy);
    }

    pub fn get_policy(&self, topic: &str) -> TopicPolicy {
        if let Some(p) = self.policies.get(topic) {
            return p.clone();
        }
        for entry in self.pattern_policies.iter() {
            if topic.starts_with(entry.key().trim_end_matches('*')) {
                return entry.value().clone();
            }
        }
        TopicPolicy::default()
    }

    pub fn find_producer(&self, topic: &str) -> Option<Arc<dyn Producer>> {
        let guard = self.producers.try_read().ok()?;
        for entry in guard.iter() {
            for pat in &entry.patterns {
                if match_pattern(pat, topic) {
                    return Some(entry.producer.clone());
                }
            }
        }
        None
    }

    pub async fn scheduler_tick(&self) {
        self.flush_coalesced();
        let now = Instant::now();
        let mut producer_batches: HashMap<String, Vec<String>> = HashMap::new();

        for entry in self.inner.topics.iter() {
            let topic = entry.key().clone();
            let state = entry.value();
            let policy = self.get_policy(&topic);

            if policy.push_only {
                continue;
            }

            if state.in_flight {
                continue;
            }

            if let Some(last_pub) = state.last_publish {
                let elapsed = now.duration_since(last_pub).as_millis() as u64;
                if elapsed < policy.ttl_ms {
                    continue;
                }
            }

            if let Some(last_ref) = self.last_refresh.get(&topic) {
                let elapsed = now.duration_since(*last_ref).as_millis() as u64;
                if elapsed < policy.min_interval_ms {
                    continue;
                }
            }

            if let Some(producer) = self.find_producer(&topic) {
                let id = get_producer_id(&producer).await;
                producer_batches.entry(id).or_default().push(topic);
            }
        }

        for (id, topics) in producer_batches {
            if let Some(producer) = self.find_producer(&topics[0]) {
                for topic in &topics {
                    self.last_refresh.insert(topic.clone(), now);
                    if let Some(mut state) = self.inner.topics.get_mut(topic) {
                        state.in_flight = true;
                    }
                }
                let t = topics.clone();
                let p = producer.clone();
                tokio::spawn(async move {
                    p.refresh(&t).await;
                });
                debug!("Scheduler dispatched {} topics to producer {}", topics.len(), id);
            }
        }
    }
}

fn match_pattern(pattern: &str, topic: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        topic.starts_with(prefix)
    } else {
        pattern == topic
    }
}

async fn get_producer_id(producer: &Arc<dyn Producer>) -> String {
    producer.topic_patterns().first().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dashmap::DashMap;

    #[test]
    fn test_coalesce_queue() {
        let inner = Arc::new(super::super::Inner {
            topics: DashMap::new(),
            subscriptions: DashMap::new(),
        });
        let registry = ProducerRegistry::new(inner);

        registry.request_refresh("market:quote:AAPL");
        registry.request_refresh("market:quote:TSLA");
        registry.request_refresh("market:quote:AAPL");

        assert_eq!(registry.coalesce_queue.len(), 1);
        let entries = registry.coalesce_queue.iter().next().unwrap();
        assert!(entries.value().len() >= 2);
    }

    #[test]
    fn test_flush_clears_queue() {
        let inner = Arc::new(super::super::Inner {
            topics: DashMap::new(),
            subscriptions: DashMap::new(),
        });
        let registry = ProducerRegistry::new(inner);

        registry.request_refresh("unknown:topic");
        registry.flush_coalesced();

        assert!(registry.coalesce_queue.is_empty());
    }
}
