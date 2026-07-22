use std::sync::Arc;

use async_trait::async_trait;

use crate::python_runner::daemon::DaemonClient;
use crate::quotes::AsyncQuoteProvider;
use crate::quotes::{AssetType, CanonicalSymbol, Market, Quote, QuoteProviderError};

pub struct DaemonQuoteProvider {
    daemon: Arc<DaemonClient>,
}

impl DaemonQuoteProvider {
    pub fn new(daemon: Arc<DaemonClient>) -> Self {
        Self { daemon }
    }
}

#[async_trait]
impl AsyncQuoteProvider for DaemonQuoteProvider {
    fn name(&self) -> &'static str {
        "yfinance"
    }

    async fn get_quotes(&self, symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
        let yf_names: Vec<String> = symbols
            .iter()
            .filter_map(|s| s.provider_symbol("yfinance").ok())
            .collect();
        if yf_names.is_empty() {
            return Ok(Vec::new());
        }
        let refs: Vec<&str> = yf_names.iter().map(String::as_str).collect();

        let response = self
            .daemon
            .batch_quotes(&refs)
            .await
            .map_err(|e| QuoteProviderError::ProviderUnavailable(e.to_string()))?;

        let quotes_array = response
            .get("quotes")
            .and_then(|q| q.as_array())
            .cloned()
            .unwrap_or_default();

        let mut quotes = Vec::new();
        for val in &quotes_array {
            if val.get("error").is_some() {
                continue;
            }
            let sym_str = val.get("symbol").and_then(|s| s.as_str()).unwrap_or("");
            let symbol = match CanonicalSymbol::new(sym_str) {
                Ok(s) => s,
                Err(_) => continue,
            };
            let price = val.get("price").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if price <= 0.0 {
                continue;
            }
            quotes.push(Quote {
                symbol,
                market: Market::China,
                asset_type: AssetType::Equity,
                price,
                bid: None,
                ask: None,
                volume: val.get("volume").and_then(|v| v.as_f64()),
                timestamp: val.get("timestamp").and_then(|v| v.as_i64()).unwrap_or(0),
            });
        }
        Ok(quotes)
    }
}
