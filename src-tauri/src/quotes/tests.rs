use super::*;
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::Mutex;

fn symbol() -> CanonicalSymbol {
    CanonicalSymbol::new("aapl").unwrap()
}

fn quote() -> Quote {
    Quote {
        symbol: symbol(),
        market: Market::Us,
        asset_type: AssetType::Equity,
        price: 100.0,
        bid: Some(99.0),
        ask: Some(101.0),
        volume: Some(10.0),
        timestamp: 1,
    }
}

fn quote_for(value: &str, price: f64) -> Quote {
    Quote {
        symbol: CanonicalSymbol::new(value).unwrap(),
        price,
        ..quote()
    }
}

fn quote_for_ts(value: &str, price: f64, timestamp: i64) -> Quote {
    Quote {
        symbol: CanonicalSymbol::new(value).unwrap(),
        price,
        timestamp,
        ..quote()
    }
}

fn akshare_client(runner: Arc<MockPythonScriptRunner>) -> AkshareQuoteBatchClient<MockPythonScriptRunner> {
    AkshareQuoteBatchClient::with_config(runner, std::time::Duration::from_secs(5), 1)
}

struct StubProvider {
    result: Result<Quote, QuoteProviderError>,
}

struct MockPythonScriptRunner {
    responses: Mutex<Vec<(String, Result<String, String>)>>,
    calls: Mutex<Vec<Vec<String>>>,
}

impl MockPythonScriptRunner {
    fn new(responses: Vec<(String, Result<String, String>)>) -> Self {
        Self {
            responses: Mutex::new(responses),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl PythonScriptRunner for MockPythonScriptRunner {
    async fn run_script(&self, _script: &str, args: &[&str]) -> Result<String, crate::python_runner::PythonError> {
        self.calls.lock().unwrap().push(args.iter().map(|arg| (*arg).to_string()).collect());
        let endpoint = args.first().copied().unwrap_or_default();
        let response = {
            let mut responses = self.responses.lock().unwrap();
            responses.iter().position(|(expected, _)| expected == endpoint).map(|index| responses.remove(index))
        };
        match response {
            Some((_, Ok(value))) => Ok(value),
            Some((_, Err(message))) => Err(crate::python_runner::PythonError::Script(message)),
            None => Err(crate::python_runner::PythonError::Script(format!("unexpected endpoint: {endpoint}"))),
        }
    }
}

impl QuoteProvider for StubProvider {
    fn name(&self) -> &'static str {
        "stub"
    }

    fn get_quote(&self, _symbol: &CanonicalSymbol) -> Result<Quote, QuoteProviderError> {
        self.result.clone()
    }
}

#[test]
fn canonical_symbol_normalizes_case_and_whitespace() {
    assert_eq!(symbol().as_str(), "AAPL");
}

#[test]
fn canonical_symbol_normalizes_shanghai_provider_suffix() {
    assert_eq!(CanonicalSymbol::new("601166.SS").unwrap().as_str(), "601166.SH");
}

#[test]
fn canonical_symbol_rejects_whitespace_and_unsupported_formats() {
    for value in [" AAPL", "AAPL ", "AAPL US", "601166.XX", "60116.SH", "AAPL/US"] {
        assert!(CanonicalSymbol::new(value).is_err(), "{value}");
    }
}

#[test]
fn canonical_symbol_maps_provider_symbols() {
    let shanghai = CanonicalSymbol::new("601166.SS").unwrap();
    let shenzhen = CanonicalSymbol::new("000001.SZ").unwrap();

    assert_eq!(shanghai.provider_symbol("python"), Ok("601166.SS".into()));
    assert_eq!(shanghai.provider_symbol("akshare"), Ok("sh601166".into()));
    assert_eq!(shenzhen.provider_symbol("akshare"), Ok("sz000001".into()));
    assert_eq!(shanghai.provider_symbol("unknown"), Err(QuoteProviderError::UnsupportedProvider("unknown".into())));
}

#[test]
fn quote_quality_accepts_valid_quote() {
    assert_eq!(quote().validate(), Ok(QuoteQuality::Valid));
}

#[test]
fn quote_quality_rejects_crossed_market() {
    let mut value = quote();
    value.bid = Some(102.0);
    assert_eq!(value.validate(), Err(QuoteProviderError::CrossedMarket("AAPL".into())));
}

#[test]
fn quote_quality_rejects_non_positive_price() {
    for price in [0.0, -1.0] {
        assert_eq!(quote_for("AAPL", price).validate(), Err(QuoteProviderError::InvalidPrice("AAPL".into())));
    }
}

#[test]
fn router_falls_back_when_provider_is_unavailable() {
    let expected = quote();
    let router = QuoteProviderRouter::new(vec![
        Box::new(StubProvider {
            result: Err(QuoteProviderError::ProviderUnavailable("primary".into())),
        }),
        Box::new(StubProvider {
            result: Ok(expected.clone()),
        }),
    ]);

    assert_eq!(router.get_quote(&symbol()), Ok(expected));
}

#[test]
fn router_returns_all_providers_failed_when_empty() {
    let router = QuoteProviderRouter::new(Vec::new());
    assert_eq!(router.get_quote(&symbol()), Err(QuoteProviderError::AllProvidersFailed));
}

struct AsyncStubProvider {
    name: &'static str,
    result: Result<Vec<Quote>, QuoteProviderError>,
}

#[async_trait]
impl AsyncQuoteProvider for AsyncStubProvider {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn get_quotes(&self, _symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
        self.result.clone()
    }
}

#[tokio::test]
async fn async_router_merges_by_symbol_and_preserves_request_order() {
    let router = AsyncQuoteProviderRouter::new(vec![
        Box::new(AsyncStubProvider {
            name: "primary",
            result: Ok(vec![quote_for("MSFT", 200.0), quote_for("AAPL", 100.0)]),
        }),
    ]);
    let symbols = vec![
        CanonicalSymbol::new("aapl").unwrap(),
        CanonicalSymbol::new("MSFT").unwrap(),
        CanonicalSymbol::new("AAPL").unwrap(),
    ];

    let result = router.get_quotes(&symbols).await.unwrap();

    assert_eq!(result.iter().map(|quote| quote.symbol.as_str()).collect::<Vec<_>>(), vec!["AAPL", "MSFT"]);
}

#[tokio::test]
async fn async_router_falls_back_for_unavailable_and_invalid_items() {
    let mut invalid = quote_for("AAPL", 100.0);
    invalid.price = f64::NAN;
    let router = AsyncQuoteProviderRouter::new(vec![
        Box::new(AsyncStubProvider {
            name: "python",
            result: Ok(vec![invalid, quote_for("MSFT", 200.0)]),
        }),
        Box::new(AsyncStubProvider {
            name: "akshare",
            result: Ok(vec![quote_for("AAPL", 101.0)]),
        }),
    ]);
    let symbols = vec![CanonicalSymbol::new("AAPL").unwrap(), CanonicalSymbol::new("MSFT").unwrap()];

    let result = router.get_quotes(&symbols).await.unwrap();

    assert_eq!(result, vec![quote_for("AAPL", 101.0), quote_for("MSFT", 200.0)]);
}

#[tokio::test]
async fn async_router_skips_unavailable_provider() {
    let router = AsyncQuoteProviderRouter::new(vec![
        Box::new(AsyncStubProvider {
            name: "python",
            result: Err(QuoteProviderError::ProviderUnavailable("offline".into())),
        }),
        Box::new(AsyncStubProvider {
            name: "akshare",
            result: Ok(vec![quote()]),
        }),
    ]);

    assert_eq!(router.get_quotes(&[symbol()]).await, Ok(vec![quote()]));
}

#[tokio::test]
async fn akshare_client_parses_quote_envelope() {
    let runner = Arc::new(MockPythonScriptRunner::new(vec![
        ("eastmoney_quote_snapshot".into(), Ok(r#"{"success":true,"timestamp":1700000000,"data":[{"symbol":"600000","price":12.5,"volume":"42"}]}"#.into())),
    ]));
    let result = akshare_client(runner.clone()).batch_quotes(&["600000.SH".into()]).await.unwrap();

    assert_eq!(result[0].symbol.as_str(), "600000.SH");
    assert_eq!(result[0].price, 12.5);
    assert_eq!(result[0].volume, Some(42.0));
    assert_eq!(result[0].timestamp, 1700000000);
    assert_eq!(runner.calls(), vec![vec!["eastmoney_quote_snapshot".to_string(), "600000".to_string()]]);
}

#[tokio::test]
async fn akshare_client_falls_back_to_sina_for_missing_eastmoney_quote() {
    let runner = Arc::new(MockPythonScriptRunner::new(vec![
        ("eastmoney_quote_snapshot".into(), Ok(r#"{"success":true,"data":[]}"#.into())),
        ("sina_quote_snapshot".into(), Ok(r#"{"success":true,"timestamp":1700000001,"data":[{"symbol":"000001","price":8.8}]}"#.into())),
    ]));
    let result = akshare_client(runner.clone()).batch_quotes(&["000001.SZ".into()]).await.unwrap();

    assert_eq!(result[0].price, 8.8);
    assert_eq!(runner.calls(), vec![
        vec!["eastmoney_quote_snapshot".to_string(), "000001".to_string()],
        vec!["sina_quote_snapshot".to_string(), "000001".to_string()],
    ]);
}

#[tokio::test]
async fn akshare_client_falls_back_when_eastmoney_envelope_is_malformed() {
    let runner = Arc::new(MockPythonScriptRunner::new(vec![
        ("eastmoney_quote_snapshot".into(), Ok("not-json".into())),
        ("sina_quote_snapshot".into(), Ok(r#"{"success":true,"data":[{"symbol":"600000","price":13.0}]}"#.into())),
    ]));
    let result = akshare_client(runner).batch_quotes(&["600000.SH".into()]).await.unwrap();

    assert_eq!(result[0].price, 13.0);
}

#[tokio::test]
async fn akshare_client_falls_back_when_eastmoney_envelope_failed() {
    let runner = Arc::new(MockPythonScriptRunner::new(vec![
        ("eastmoney_quote_snapshot".into(), Ok(r#"{"success":false,"error":"upstream failed"}"#.into())),
        ("sina_quote_snapshot".into(), Ok(r#"{"success":true,"data":[{"symbol":"000001","price":9.1}]}"#.into())),
    ]));
    let result = akshare_client(runner).batch_quotes(&["000001.SZ".into()]).await.unwrap();

    assert_eq!(result[0].price, 9.1);
}

struct FixedClock(u64);

impl Clock for FixedClock {
    fn now(&self) -> u64 {
        self.0
    }
}

struct CountingAsyncStubProvider {
    calls: Arc<AtomicUsize>,
    result: Result<Vec<Quote>, QuoteProviderError>,
}

#[async_trait]
impl AsyncQuoteProvider for CountingAsyncStubProvider {
    fn name(&self) -> &'static str {
        "python"
    }

    async fn get_quotes(&self, _symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.result.clone()
    }
}

#[tokio::test]
async fn async_router_records_cooldown_after_rate_limit_and_skips_provider() {
    let calls = Arc::new(AtomicUsize::new(0));
    let cooldown = Arc::new(InMemoryProviderCooldown::default());
    let router = AsyncQuoteProviderRouter::with_dependencies(
        vec![
            Box::new(CountingAsyncStubProvider {
                calls: calls.clone(),
                result: Err(QuoteProviderError::RateLimited("slow down".into())),
            }),
            Box::new(AsyncStubProvider {
                name: "akshare",
                result: Ok(vec![quote()]),
            }),
        ],
        Arc::new(FixedClock(100)),
        cooldown.clone(),
    );

    assert_eq!(router.get_quotes(&[symbol()]).await, Ok(vec![quote()]));
    assert_eq!(router.get_quotes(&[symbol()]).await, Ok(vec![quote()]));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(cooldown.is_cooling_down("python", 100));
}

#[test]
fn quote_provider_errors_define_cooldown_categories() {
    assert_eq!(QuoteProviderError::RateLimited("x".into()).cooldown_seconds(), Some(60));
    assert_eq!(QuoteProviderError::Authentication("x".into()).cooldown_seconds(), Some(300));
    assert_eq!(QuoteProviderError::Entitlement("x".into()).cooldown_seconds(), Some(300));
    assert_eq!(QuoteProviderError::Timeout("x".into()).cooldown_seconds(), Some(30));
    assert_eq!(QuoteProviderError::ServiceUnavailable("x".into()).cooldown_seconds(), Some(30));
}

struct StaticStubFallback {
    quotes: HashMap<String, Quote>,
}

impl StaticQuoteFallback for StaticStubFallback {
    fn get_quote(&self, symbol: &CanonicalSymbol) -> Option<Quote> {
        self.quotes.get(symbol.as_str()).cloned()
    }
}

#[tokio::test]
async fn async_router_falls_back_to_fresh_cache() {
    let cache = Arc::new(QuoteCache::new(30));
    let cached = quote_for_ts("AAPL", 105.0, 95);
    cache.store(&[cached.clone()]);

    let router = AsyncQuoteProviderRouter::with_cache_and_fallback(
        vec![
            Box::new(AsyncStubProvider {
                name: "python",
                result: Err(QuoteProviderError::ProviderUnavailable("offline".into())),
            }),
        ],
        Arc::new(FixedClock(100)),
        Arc::new(InMemoryProviderCooldown::default()),
        Some(cache),
        None,
    );

    let result = router.get_quotes(&[CanonicalSymbol::new("AAPL").unwrap()]).await.unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].price, 105.0);
}

#[tokio::test]
async fn async_router_falls_back_to_stale_cache_when_fresh_expired() {
    let cache = QuoteCache {
        entries: Mutex::new(HashMap::new()),
        fresh_ttl_secs: 30,
        clock: Arc::new(FixedClock(500)),
    };
    let cache = Arc::new(cache);
    let stale_q = quote_for("AAPL", 105.0);
    cache.store(&[stale_q.clone()]);

    let router = AsyncQuoteProviderRouter::with_cache_and_fallback(
        vec![
            Box::new(AsyncStubProvider {
                name: "python",
                result: Err(QuoteProviderError::ProviderUnavailable("offline".into())),
            }),
        ],
        Arc::new(FixedClock(500)),
        Arc::new(InMemoryProviderCooldown::default()),
        Some(cache),
        None,
    );

    let result = router.get_quotes(&[CanonicalSymbol::new("AAPL").unwrap()]).await.unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].price, 105.0);
}

#[tokio::test]
async fn async_router_falls_back_to_static_fallback() {
    let mut fallback_quotes = HashMap::new();
    fallback_quotes.insert("AAPL".to_string(), quote_for("AAPL", 110.0));

    let router = AsyncQuoteProviderRouter::with_cache_and_fallback(
        vec![
            Box::new(AsyncStubProvider {
                name: "python",
                result: Err(QuoteProviderError::ProviderUnavailable("offline".into())),
            }),
        ],
        Arc::new(FixedClock(100)),
        Arc::new(InMemoryProviderCooldown::default()),
        None,
        Some(Arc::new(StaticStubFallback { quotes: fallback_quotes })),
    );

    let result = router.get_quotes(&[CanonicalSymbol::new("AAPL").unwrap()]).await.unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].price, 110.0);
}

#[tokio::test]
async fn async_router_returns_all_providers_failed_without_cache_or_fallback() {
    let router = AsyncQuoteProviderRouter::with_cache_and_fallback(
        vec![
            Box::new(AsyncStubProvider {
                name: "python",
                result: Err(QuoteProviderError::ProviderUnavailable("offline".into())),
            }),
        ],
        Arc::new(FixedClock(100)),
        Arc::new(InMemoryProviderCooldown::default()),
        None,
        None,
    );

    let result = router.get_quotes(&[CanonicalSymbol::new("AAPL").unwrap()]).await;
    assert_eq!(result, Err(QuoteProviderError::AllProvidersFailed));
}

#[tokio::test]
async fn async_router_prefers_live_provider_over_cache() {
    let cache = Arc::new(QuoteCache::new(30));
    let cached = quote_for("AAPL", 105.0);
    cache.store(&[cached]);

    let router = AsyncQuoteProviderRouter::with_cache_and_fallback(
        vec![
            Box::new(AsyncStubProvider {
                name: "python",
                result: Ok(vec![quote_for("AAPL", 150.0)]),
            }),
        ],
        Arc::new(FixedClock(100)),
        Arc::new(InMemoryProviderCooldown::default()),
        Some(cache),
        None,
    );

    let result = router.get_quotes(&[CanonicalSymbol::new("AAPL").unwrap()]).await.unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].price, 150.0);
}

#[tokio::test]
async fn async_router_mixes_provider_and_cache() {
    let cache = Arc::new(QuoteCache::new(30));
    let cached = quote_for("AAPL", 105.0);
    cache.store(&[cached]);

    let router = AsyncQuoteProviderRouter::with_cache_and_fallback(
        vec![
            Box::new(AsyncStubProvider {
                name: "python",
                result: Ok(vec![quote_for("MSFT", 200.0)]),
            }),
        ],
        Arc::new(FixedClock(100)),
        Arc::new(InMemoryProviderCooldown::default()),
        Some(cache),
        None,
    );

    let symbols = vec![
        CanonicalSymbol::new("AAPL").unwrap(),
        CanonicalSymbol::new("MSFT").unwrap(),
    ];
    let result = router.get_quotes(&symbols).await.unwrap();
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].price, 105.0);
    assert_eq!(result[1].price, 200.0);
    assert_eq!(result[0].symbol.as_str(), "AAPL");
    assert_eq!(result[1].symbol.as_str(), "MSFT");
}
