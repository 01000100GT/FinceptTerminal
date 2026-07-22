use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::{Mutex, Semaphore};

use crate::python_runner::{PythonError, PythonRunner};

use super::domain::{AssetType, CanonicalSymbol, Market, Quote, QuoteProviderError};
use super::async_port::AkshareQuoteBatchPort;

#[async_trait]
pub trait PythonScriptRunner: Send + Sync {
    async fn run_script(&self, script: &str, args: &[&str]) -> Result<String, PythonError>;
}

#[async_trait]
impl PythonScriptRunner for PythonRunner {
    async fn run_script(&self, script: &str, args: &[&str]) -> Result<String, PythonError> {
        PythonRunner::run_script(self, script, args, |_| Ok(())).await
    }
}

pub struct AkshareQuoteBatchClient<R = PythonRunner> {
    runner: Arc<R>,
    cache: Arc<Mutex<HashMap<CanonicalSymbol, CachedQuote>>>,
    request_limit: Arc<Semaphore>,
    snapshot_ttl: Duration,
}

struct CachedQuote {
    quote: Quote,
    stored_at: Instant,
}

impl<R> AkshareQuoteBatchClient<R> {
    pub fn with_config(runner: Arc<R>, snapshot_ttl: Duration, max_concurrency: usize) -> Self {
        Self {
            runner,
            cache: Arc::new(Mutex::new(HashMap::new())),
            request_limit: Arc::new(Semaphore::new(max_concurrency.max(1))),
            snapshot_ttl,
        }
    }
}

impl AkshareQuoteBatchClient<PythonRunner> {
    pub fn new(runner: Arc<PythonRunner>) -> Self {
        Self::with_config(runner, Duration::from_secs(5), 2)
    }
}

#[async_trait]
impl<R> AkshareQuoteBatchPort for AkshareQuoteBatchClient<R>
where
    R: PythonScriptRunner + 'static,
{
    async fn batch_quotes(&self, symbols: &[String]) -> Result<Vec<Quote>, QuoteProviderError> {
        let requested = symbols
            .iter()
            .filter_map(|symbol| CanonicalSymbol::new(symbol.clone()).ok())
            .collect::<Vec<_>>();
        if requested.is_empty() {
            return Ok(Vec::new());
        }

        let mut quotes = self.cached_quotes(&requested).await;
        let missing = requested
            .iter()
            .filter(|symbol| !quotes.iter().any(|quote| quote.symbol == **symbol))
            .cloned()
            .collect::<Vec<_>>();
        if missing.is_empty() {
            return ordered_quotes(&requested, quotes);
        }

        let args = provider_args(&missing);
        let _permit = self.request_limit.acquire().await.map_err(|_| unavailable("request limiter closed"))?;
        let eastmoney = self.fetch("eastmoney_quote_snapshot", &args).await;
        let east_quotes = eastmoney.as_ref().ok().and_then(|value| parse_envelope(value, &missing).ok()).unwrap_or_default();
        let east_symbols = east_quotes.iter().map(|quote| quote.symbol.clone()).collect::<Vec<_>>();
        quotes.extend(east_quotes);

        let sina_missing = missing
            .iter()
            .filter(|symbol| !east_symbols.iter().any(|item| item == *symbol))
            .cloned()
            .collect::<Vec<_>>();
        if !sina_missing.is_empty() {
            let sina_args = provider_args(&sina_missing);
            if let Ok(value) = self.fetch("sina_quote_snapshot", &sina_args).await {
                quotes.extend(parse_envelope(&value, &sina_missing).unwrap_or_default());
            }
        }

        self.store_quotes(&quotes).await;
        ordered_quotes(&requested, quotes)
    }
}

impl<R> AkshareQuoteBatchClient<R>
where
    R: PythonScriptRunner + 'static,
{
    async fn fetch(&self, endpoint: &str, symbols: &[String]) -> Result<Value, QuoteProviderError> {
        let mut args = vec![endpoint.to_string()];
        args.extend(symbols.iter().cloned());
        let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
        let output = self.runner.run_script("akshare_stocks_realtime.py", &refs).await.map_err(|error| unavailable(error.to_string()))?;
        serde_json::from_str(&output).map_err(|error| unavailable(error.to_string()))
    }

    async fn cached_quotes(&self, symbols: &[CanonicalSymbol]) -> Vec<Quote> {
        let mut cache = self.cache.lock().await;
        cache.retain(|_, value| value.stored_at.elapsed() < self.snapshot_ttl);
        symbols.iter().filter_map(|symbol| cache.get(symbol).map(|value| value.quote.clone())).collect()
    }

    async fn store_quotes(&self, quotes: &[Quote]) {
        let mut cache = self.cache.lock().await;
        for quote in quotes {
            cache.insert(quote.symbol.clone(), CachedQuote { quote: quote.clone(), stored_at: Instant::now() });
        }
    }
}

fn parse_envelope(value: &Value, requested: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
    if !value.get("success").and_then(Value::as_bool).unwrap_or(false) {
        return Err(unavailable(value.get("error").and_then(Value::as_str).unwrap_or("quote source failed")));
    }
    let Some(rows) = value.get("data").and_then(Value::as_array) else { return Ok(Vec::new()) };
    let timestamp = value.get("timestamp").and_then(Value::as_i64).unwrap_or_else(|| chrono::Utc::now().timestamp());
    Ok(rows.iter().filter_map(|row| parse_row(row, requested, timestamp)).collect())
}

fn parse_row(row: &Value, requested: &[CanonicalSymbol], timestamp: i64) -> Option<Quote> {
    let code = row.get("symbol")?.as_str()?.trim();
    let symbol = requested.iter().find(|item| stock_code(item) == code)?.clone();
    let price = number(row.get("price"))?;
    Some(Quote { symbol, market: Market::China, asset_type: AssetType::Equity, price, bid: None, ask: None, volume: number(row.get("volume")), timestamp })
}

fn provider_args(symbols: &[CanonicalSymbol]) -> Vec<String> {
    symbols.iter().map(|symbol| stock_code(symbol).to_string()).collect()
}

fn stock_code(symbol: &CanonicalSymbol) -> &str {
    symbol.as_str().split_once('.').map(|(code, _)| code).unwrap_or(symbol.as_str())
}

fn number(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().or_else(|| value?.as_str()?.parse().ok())
}

fn ordered_quotes(requested: &[CanonicalSymbol], mut quotes: Vec<Quote>) -> Result<Vec<Quote>, QuoteProviderError> {
    quotes.sort_by_key(|quote| requested.iter().position(|symbol| symbol == &quote.symbol));
    Ok(quotes)
}

fn unavailable(message: impl Into<String>) -> QuoteProviderError {
    QuoteProviderError::ProviderUnavailable(message.into())
}
