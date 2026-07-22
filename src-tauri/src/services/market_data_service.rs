use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

use crate::datahub::producer::{Producer, TopicPolicy};
use crate::datahub::DataHub;
use crate::python_runner::daemon::DaemonClient;
use crate::quotes::AsyncQuoteProviderRouter;
use crate::quotes::{CanonicalSymbol, Quote};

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
    quote_router: Arc<AsyncQuoteProviderRouter>,
}

impl MarketDataService {
    pub fn new(datahub: Arc<DataHub>, daemon: Arc<DaemonClient>, quote_router: Arc<AsyncQuoteProviderRouter>) -> Self {
        Self { datahub, daemon, quote_router }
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
                symbols.push(sym.to_string());
            }
        }

        if symbols.is_empty() {
            return;
        }

        let canonical: Vec<CanonicalSymbol> = symbols
            .iter()
            .filter_map(|s| CanonicalSymbol::new(s.as_str()).ok())
            .collect();

        if !canonical.is_empty() {
            match self.quote_router.get_quotes(&canonical).await {
                Ok(quotes) => {
                    for quote in &quotes {
                        let topic = format!("market:quote:{}", quote.symbol.as_str());
                        self.datahub.publish(&topic, quote_to_value(quote));
                    }
                    self.quote_router.cache_quotes(&quotes);
                    info!("Published {} quotes via router to DataHub", quotes.len());
                }
                Err(e) => {
                    warn!("Quote router failed: {}, falling back to daemon", e);
                    self.refresh_via_daemon(&symbols).await;
                }
            }
        } else {
            self.refresh_via_daemon(&symbols).await;
        }
    }
}

fn quote_to_value(quote: &Quote) -> serde_json::Value {
    serde_json::json!({
        "symbol": quote.symbol.as_str(),
        "price": quote.price,
        "volume": quote.volume,
        "timestamp": quote.timestamp,
    })
}

impl MarketDataService {
    async fn refresh_via_daemon(&self, symbols: &[String]) {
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
                info!("Published {} quotes via daemon to DataHub", quotes.len());
            }
            Err(e) => {
                warn!("Failed to fetch quotes from yfinance daemon: {}", e);
            }
        }
    }
}
