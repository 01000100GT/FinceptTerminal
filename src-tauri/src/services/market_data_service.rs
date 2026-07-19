use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::datahub::producer::{Producer, TopicPolicy};
use crate::datahub::DataHub;
use crate::python_runner::daemon::DaemonClient;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuoteData {
    pub symbol: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub price: f64,
    #[serde(default)]
    pub change: f64,
    pub change_percent: f64,
    #[serde(default)]
    pub high: f64,
    #[serde(default)]
    pub low: f64,
    #[serde(default)]
    pub volume: f64,
    #[serde(default)]
    pub open: f64,
    #[serde(default)]
    pub previous_close: f64,
    #[serde(default)]
    pub timestamp: i64,
    #[serde(default)]
    pub exchange: String,
}

pub struct MarketDataService {
    datahub: Arc<DataHub>,
    daemon: Arc<DaemonClient>,
}

impl MarketDataService {
    pub fn new(datahub: Arc<DataHub>, daemon: Arc<DaemonClient>) -> Self {
        Self { datahub, daemon }
    }

    pub async fn setup_policies(&self) {
        let mut quote_policy = TopicPolicy::default();
        quote_policy.ttl_ms = 30_000;
        quote_policy.min_interval_ms = 2_000;
        self.datahub.set_pattern_policy("market:quote:*", quote_policy);

        let mut spark_policy = TopicPolicy::default();
        spark_policy.ttl_ms = 10 * 60_000;
        spark_policy.min_interval_ms = 30_000;
        self.datahub.set_pattern_policy("market:sparkline:*", spark_policy);

        let mut hist_policy = TopicPolicy::default();
        hist_policy.ttl_ms = 30 * 60_000;
        hist_policy.min_interval_ms = 60_000;
        self.datahub.set_pattern_policy("market:history:*", hist_policy);
    }
}

#[async_trait]
impl Producer for MarketDataService {
    fn topic_patterns(&self) -> Vec<String> {
        vec![
            "market:quote:*".into(),
            "market:sparkline:*".into(),
            "market:history:*".into(),
        ]
    }

    fn max_requests_per_sec(&self) -> u32 {
        10
    }

    async fn refresh(&self, topics: &[String]) {
        debug!("MarketDataService::refresh called with {} topics", topics.len());

        let mut symbols = Vec::new();
        for topic in topics {
            if let Some(sym) = topic.strip_prefix("market:quote:") {
                symbols.push(sym);
            }
        }

        if symbols.is_empty() {
            return;
        }

        let refs: Vec<&str> = symbols.iter().map(|s| &s[..]).collect();

        match self.daemon.batch_quotes(&refs).await {
            Ok(response) => {
                let quotes = response.get("quotes")
                    .and_then(|q| q.as_array())
                    .cloned()
                    .unwrap_or_default();

                for quote_val in &quotes {
                    if let Some(sym) = quote_val.get("symbol").and_then(|s| s.as_str()) {
                        if let Some(error) = quote_val.get("error") {
                            debug!("Quote error for {}: {:?}", sym, error);
                            continue;
                        }
                        let topic = format!("market:quote:{}", sym);
                        self.datahub.publish(&topic, quote_val.clone());
                    }
                }

                // Handle sparklines
                if let Some(sparklines) = response.get("sparklines") {
                    for (sym, _data) in sparklines.as_object().unwrap_or(&serde_json::Map::new()) {
                        let topic = format!("market:sparkline:{}", sym);
                        self.datahub.publish(&topic, sparklines[sym].clone());
                    }
                }

                // Handle histories
                if let Some(histories) = response.get("histories") {
                    if let Some(hist_array) = histories.as_array() {
                        for hist in hist_array {
                            if let Some(sym) = hist.get("symbol").and_then(|s| s.as_str()) {
                                let topic = format!("market:history:{}", sym);
                                self.datahub.publish(&topic, hist.clone());
                            }
                        }
                    }
                }

                info!("Published {} quotes to DataHub", quotes.len());
            }
            Err(e) => {
                tracing::warn!("Failed to fetch quotes from yfinance daemon: {}", e);
            }
        }
    }
}
