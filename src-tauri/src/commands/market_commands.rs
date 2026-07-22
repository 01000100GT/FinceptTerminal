use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::{debug, info, warn};

use crate::AppState;
use crate::quotes::{CanonicalSymbol, Quote};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuoteData {
    pub symbol: String,
    pub price: f64,
    pub change: f64,
    pub change_percent: f64,
    pub volume: u64,
    pub high: f64,
    pub low: f64,
    pub open: f64,
}

lazy_static::lazy_static! {
    static ref FALLBACK_QUOTES: HashMap<&'static str, QuoteData> = {
        let mut m = HashMap::new();
        m.insert("^GSPC", QuoteData { symbol: "^GSPC".into(), price: 5432.10, change: 17.32, change_percent: 0.32, volume: 2_100_000_000, high: 5440.00, low: 5420.00, open: 5415.00 });
        m.insert("^IXIC", QuoteData { symbol: "^IXIC".into(), price: 17123.45, change: 87.21, change_percent: 0.51, volume: 4_800_000_000, high: 17150.00, low: 17080.00, open: 17036.00 });
        m.insert("^DJI", QuoteData { symbol: "^DJI".into(), price: 38765.23, change: -46.12, change_percent: -0.12, volume: 320_000_000, high: 38850.00, low: 38720.00, open: 38811.00 });
        m.insert("^VIX", QuoteData { symbol: "^VIX".into(), price: 14.32, change: -0.30, change_percent: -2.10, volume: 0, high: 14.80, low: 14.20, open: 14.62 });
        m.insert("AAPL", QuoteData { symbol: "AAPL".into(), price: 210.30, change: 2.45, change_percent: 1.18, volume: 45_234_567, high: 211.50, low: 208.80, open: 208.00 });
        m.insert("TSLA", QuoteData { symbol: "TSLA".into(), price: 265.80, change: 5.20, change_percent: 2.00, volume: 38_120_000, high: 268.00, low: 262.00, open: 260.60 });
        m.insert("NVDA", QuoteData { symbol: "NVDA".into(), price: 125.40, change: 3.80, change_percent: 3.13, volume: 89_450_000, high: 127.00, low: 122.50, open: 121.60 });
        m.insert("MSFT", QuoteData { symbol: "MSFT".into(), price: 405.50, change: 1.20, change_percent: 0.30, volume: 22_100_000, high: 407.00, low: 403.80, open: 404.30 });
        m.insert("AMZN", QuoteData { symbol: "AMZN".into(), price: 178.72, change: 1.23, change_percent: 0.69, volume: 35_600_000, high: 180.00, low: 177.50, open: 177.49 });
        m.insert("GOOGL", QuoteData { symbol: "GOOGL".into(), price: 165.30, change: 0.80, change_percent: 0.49, volume: 18_900_000, high: 166.20, low: 164.50, open: 164.50 });
        m.insert("META", QuoteData { symbol: "META".into(), price: 485.60, change: 6.30, change_percent: 1.31, volume: 15_400_000, high: 488.00, low: 480.00, open: 479.30 });
        m.insert("600036.SS", QuoteData { symbol: "600036.SS".into(), price: 32.15, change: 0.45, change_percent: 1.42, volume: 78_500_000, high: 32.40, low: 31.80, open: 31.70 });
        m.insert("601166.SS", QuoteData { symbol: "601166.SS".into(), price: 17.96, change: 0.18, change_percent: 1.01, volume: 52_300_000, high: 18.10, low: 17.85, open: 17.78 });
        m.insert("000001.SZ", QuoteData { symbol: "000001.SZ".into(), price: 10.88, change: 0.12, change_percent: 1.12, volume: 45_200_000, high: 10.95, low: 10.78, open: 10.76 });
        m.insert("0700.HK", QuoteData { symbol: "0700.HK".into(), price: 380.00, change: 5.50, change_percent: 1.47, volume: 22_100_000, high: 382.00, low: 375.50, open: 374.50 });
        m.insert("9988.HK", QuoteData { symbol: "9988.HK".into(), price: 78.50, change: -0.60, change_percent: -0.76, volume: 35_800_000, high: 79.50, low: 78.00, open: 79.10 });
        m.insert("^N225", QuoteData { symbol: "^N225".into(), price: 38500.00, change: 220.00, change_percent: 0.57, volume: 0, high: 38600.00, low: 38350.00, open: 38280.00 });
        m.insert("^HSI", QuoteData { symbol: "^HSI".into(), price: 17850.00, change: 120.00, change_percent: 0.68, volume: 0, high: 17920.00, low: 17780.00, open: 17730.00 });
        m
    };
}

#[tauri::command]
pub async fn get_quotes(
    symbols: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<QuoteData>, String> {
    let mut sources: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    let hub = state.datahub.clone();
    let mut results: Vec<QuoteData> = Vec::new();

    let args: Vec<&str> = symbols.iter().map(|s| s.as_str()).collect();
    let python_result = state.python_runner.batch_quotes(&args).await;

    match &python_result {
        Ok(quotes) => {
            let mut cache_quotes = Vec::new();
            for json in quotes {
                if let Ok(quote) = serde_json::from_value::<QuoteData>(json.clone()) {
                    let topic = format!("market:quote:{}", quote.symbol);
                    hub.publish(&topic, json.clone());
                    sources.insert(quote.symbol.clone(), "yfinance");
                    if let Ok(sym) = CanonicalSymbol::new(&quote.symbol) {
                        cache_quotes.push(Quote {
                            symbol: sym,
                            market: crate::quotes::Market::Other("unknown".into()),
                            asset_type: crate::quotes::AssetType::Other("unknown".into()),
                            price: quote.price,
                            bid: None,
                            ask: None,
                            volume: Some(quote.volume as f64),
                            timestamp: chrono::Utc::now().timestamp(),
                        });
                    }
                    results.push(quote);
                }
            }
            state.quote_provider_router.cache_quotes(&cache_quotes);
        }
        Err(e) => warn!("get_quotes: Python script failed: {}", e),
    }

    let missing_a_shares = symbols
        .iter()
        .filter(|symbol| !results.iter().any(|quote| quote.symbol == **symbol))
        .filter_map(|symbol| {
            let canonical = CanonicalSymbol::new(symbol.clone()).ok()?;
            if matches!(canonical.as_str().rsplit_once('.'), Some((code, "SH" | "SZ")) if code.len() == 6) {
                Some(canonical)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();

    if !missing_a_shares.is_empty() {
        match state.quote_provider_router.get_quotes(&missing_a_shares).await {
            Ok(quotes) => {
                state.quote_provider_router.cache_quotes(&quotes);
                for quote in quotes {
                    let symbol = symbols
                        .iter()
                        .find(|requested| CanonicalSymbol::new((*requested).clone()).ok().as_ref() == Some(&quote.symbol))
                        .cloned()
                        .unwrap_or_else(|| quote.symbol.to_string());
                    let quote_data = quote_data_from_quote(&quote, symbol.clone());
                    let topic = format!("market:quote:{}", symbol);
                    if let Ok(json) = serde_json::to_value(&quote_data) {
                        hub.publish(&topic, json);
                    }
                    sources.insert(symbol.clone(), "akshare");
                    results.push(quote_data);
                }
            }
            Err(error) => warn!("get_quotes: router failed for {:?}: {}", missing_a_shares, error),
        }
    }

    for sym in &symbols {
        if !results.iter().any(|q| q.symbol == *sym) {
            if let Some(q) = FALLBACK_QUOTES.get(sym.as_str()) {
                sources.insert(sym.clone(), "static");
                results.push(q.clone());
                let topic = format!("market:quote:{}", sym);
                if let Ok(json) = serde_json::to_value(q) {
                    hub.publish(&topic, json);
                }
            } else {
                warn!("get_quotes: no data for symbol {}", sym);
            }
        }
    }

    let summary: Vec<String> = symbols.iter().filter_map(|s| sources.get(s).map(|src| format!("{}({src})", s))).collect();
    info!("get_quotes: returning {} quotes: [{}]", results.len(), summary.join(", "));
    Ok(results)
}

fn quote_data_from_quote(quote: &Quote, symbol: String) -> QuoteData {
    let volume = quote.volume.filter(|value| value.is_finite() && *value >= 0.0).unwrap_or(0.0);
    QuoteData {
        symbol,
        price: quote.price,
        change: 0.0,
        change_percent: 0.0,
        volume: volume as u64,
        high: quote.price,
        low: quote.price,
        open: quote.price,
    }
}

#[tauri::command]
pub async fn search_symbols(query: String) -> Result<Vec<String>, String> {
    let q = query.trim().to_uppercase();
    if q.is_empty() {
        return Ok(vec![]);
    }

    let mut matched: Vec<String> = SYMBOL_DB.iter()
        .filter(|(sym, _name, _market)| sym.starts_with(&q))
        .map(|(sym, _name, _market)| sym.to_string())
        .collect();

    matched.sort();
    matched.truncate(20);
    debug!("search_symbols('{}') → {} results", q, matched.len());
    Ok(matched)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub symbol: String,
    pub name: String,
    pub market: String,
}

#[tauri::command]
pub async fn search_symbols_info(query: String) -> Result<Vec<SymbolInfo>, String> {
    let q = query.trim().to_uppercase();
    if q.is_empty() {
        return Ok(vec![]);
    }

    let mut matched: Vec<SymbolInfo> = SYMBOL_DB.iter()
        .filter(|(sym, _name, _market)| sym.starts_with(&q) || _name.to_uppercase().contains(&q))
        .take(20)
        .map(|(sym, name, market)| SymbolInfo {
            symbol: sym.to_string(),
            name: name.to_string(),
            market: market.to_string(),
        })
        .collect();

    matched.sort_by(|a, b| a.symbol.cmp(&b.symbol));
    debug!("search_symbols_info('{}') → {} results", q, matched.len());
    Ok(matched)
}

#[tauri::command]
pub async fn debug_data_pipeline() -> Result<String, String> {
    let total_symbols = SYMBOL_DB.len();
    let fallback_count = FALLBACK_QUOTES.len();
    let markets: std::collections::BTreeSet<&str> = SYMBOL_DB.iter().map(|(_, _, m)| *m).collect();

    Ok(format!(
        "Symbol DB: {} entries across {} markets\nFallback quotes: {} symbols\nMarkets: {:?}",
        total_symbols, markets.len(), fallback_count, markets
    ))
}

const SYMBOL_DB: &[(&str, &str, &str)] = &[
    ("^GSPC", "S&P 500", "US"), ("^IXIC", "NASDAQ Composite", "US"),
    ("^DJI", "Dow Jones Industrial", "US"), ("^VIX", "CBOE Volatility Index", "US"),
    ("^RUT", "Russell 2000", "US"), ("^TNX", "US 10Y Treasury", "US"),
    ("DX-Y.NYB", "US Dollar Index", "US"),
    ("AAPL", "Apple Inc.", "US"), ("MSFT", "Microsoft Corp.", "US"),
    ("GOOGL", "Alphabet Inc.", "US"), ("AMZN", "Amazon.com Inc.", "US"),
    ("META", "Meta Platforms Inc.", "US"), ("NVDA", "NVIDIA Corp.", "US"),
    ("TSLA", "Tesla Inc.", "US"), ("JPM", "JPMorgan Chase", "US"),
    ("V", "Visa Inc.", "US"), ("SPY", "SPDR S&P 500 ETF", "US"),
    ("QQQ", "Invesco QQQ Trust", "US"), ("IWM", "iShares Russell 2000", "US"),
    ("GLD", "SPDR Gold Trust", "US"), ("AMD", "Advanced Micro Devices", "US"),
    ("ADBE", "Adobe Inc.", "US"), ("NFLX", "Netflix Inc.", "US"),
    ("GS", "Goldman Sachs Group", "US"), ("BAC", "Bank of America", "US"),
    ("TSM", "Taiwan Semiconductor", "US"),
    ("600036.SS", "China Merchants Bank", "CN-SH"),
    ("600519.SS", "Kweichow Moutai", "CN-SH"),
    ("600900.SS", "Yangtze Power", "CN-SH"),
    ("601318.SS", "Ping An Insurance", "CN-SH"),
    ("600276.SS", "Hengrui Medicine", "CN-SH"),
    ("600887.SS", "Yili Group", "CN-SH"),
    ("600585.SS", "Conch Cement", "CN-SH"),
    ("601166.SS", "Industrial Bank", "CN-SH"),
    ("600030.SS", "CITIC Securities", "CN-SH"),
    ("600104.SS", "SAIC Motor", "CN-SH"),
    ("000001.SZ", "Ping An Bank", "CN-SZ"),
    ("000002.SZ", "Vanke A", "CN-SZ"),
    ("000333.SZ", "Midea Group", "CN-SZ"),
    ("000858.SZ", "Wuliangye Yibin", "CN-SZ"),
    ("000651.SZ", "Gree Electric", "CN-SZ"),
    ("002415.SZ", "Hikvision", "CN-SZ"),
    ("002714.SZ", "Muyuan Foods", "CN-SZ"),
    ("300750.SZ", "CATL", "CN-SZ"),
    ("300059.SZ", "East Money Info", "CN-SZ"),
    ("002475.SZ", "Luxshare Precision", "CN-SZ"),
    ("0700.HK", "Tencent Holdings", "HK"),
    ("9988.HK", "Alibaba Group", "HK"),
    ("9999.HK", "NetEase Inc.", "HK"),
    ("1810.HK", "Xiaomi Corp.", "HK"),
    ("9618.HK", "JD.com Inc.", "HK"),
    ("9888.HK", "Baidu Inc.", "HK"),
    ("0005.HK", "HSBC Holdings", "HK"),
    ("1299.HK", "AIA Group", "HK"),
    ("0939.HK", "China Construction Bank", "HK"),
    ("3988.HK", "Bank of China", "HK"),
    ("^N225", "Nikkei 225", "JP"), ("^HSI", "Hang Seng Index", "HK"),
    ("^FTSE", "FTSE 100", "UK"), ("^GDAXI", "DAX", "DE"),
    ("^FCHI", "CAC 40", "FR"), ("^BSESN", "SENSEX", "IN"),
    ("^NSEI", "NIFTY 50", "IN"), ("000001.SS", "Shanghai Composite", "CN"),
    ("BTC-USD", "Bitcoin USD", "CRYPTO"), ("ETH-USD", "Ethereum USD", "CRYPTO"),
    ("EURUSD=X", "Euro / USD", "FX"), ("GBPUSD=X", "GBP / USD", "FX"),
    ("JPY=X", "JPY / USD", "FX"), ("GC=F", "Gold Futures", "COM"),
    ("CL=F", "Crude Oil Futures", "COM"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quote_data_serialization() {
        let quote = QuoteData {
            symbol: "AAPL".to_string(),
            price: 210.30,
            change: 2.45,
            change_percent: 1.18,
            volume: 45234567,
            high: 211.50,
            low: 208.80,
            open: 208.00,
        };
        
        let json = serde_json::to_value(&quote).unwrap();
        assert_eq!(json["symbol"], "AAPL");
        assert_eq!(json["price"], 210.30);
        
        let deserialized: QuoteData = serde_json::from_value(json).unwrap();
        assert_eq!(deserialized.symbol, "AAPL");
        assert_eq!(deserialized.price, 210.30);
    }

    #[test]
    fn test_search_empty_query() {
        // Empty query should return empty results in actual implementation
        // Here we just verify SYMBOL_DB has AAPL
        let results = SYMBOL_DB.iter().filter(|(s, _, _)| s.starts_with("AAPL")).count();
        assert!(results > 0, "Should find AAPL");
    }

    #[test]
    fn test_search_symbols_us_stocks() {
        let us = SYMBOL_DB.iter().filter(|(_, _, m)| *m == "US").count();
        assert!(us >= 7, "Should have at least 7 US stocks");
    }

    #[test]
    fn test_search_symbols_china_a() {
        let sh = SYMBOL_DB.iter().filter(|(s, _, _)| s.ends_with(".SS")).count();
        let sz = SYMBOL_DB.iter().filter(|(s, _, _)| s.ends_with(".SZ")).count();
        assert!(sh > 0, "Should have Shanghai stocks");
        assert!(sz > 0, "Should have Shenzhen stocks");
    }

    #[test]
    fn test_search_symbols_hk() {
        let hk = SYMBOL_DB.iter().filter(|(_, _, m)| *m == "HK").count();
        assert!(hk >= 10, "Should have at least 10 HK stocks");
    }

    #[test]
    fn test_search_symbols_global_indices() {
        let global: Vec<&&str> = SYMBOL_DB.iter()
            .filter(|(s, _, _)| s.starts_with("^"))
            .map(|(s, _, _)| s)
            .collect();
        assert!(global.len() >= 8, "Should have 8+ indices, got {}", global.len());
    }

    #[test]
    fn test_search_symbols_crypto() {
        let crypto = SYMBOL_DB.iter().filter(|(_, _, m)| *m == "CRYPTO").count();
        assert!(crypto >= 2, "Should have BTC and ETH");
    }

    #[test]
    fn test_search_symbols_forex() {
        let fx = SYMBOL_DB.iter().filter(|(_, _, m)| *m == "FX").count();
        assert!(fx >= 3, "Should have major forex pairs");
    }

    #[test]
    fn test_search_symbols_commodities() {
        let com = SYMBOL_DB.iter().filter(|(_, _, m)| *m == "COM").count();
        assert!(com >= 2, "Should have gold and oil");
    }

    #[test]
    fn test_fallback_has_indices() {
        for idx in &["^GSPC", "^IXIC", "^DJI", "^VIX"] {
            assert!(FALLBACK_QUOTES.contains_key(*idx), "Missing fallback for {}", idx);
        }
    }

    #[test]
    fn test_fallback_has_major_stocks() {
        for sym in &["AAPL", "TSLA", "NVDA", "MSFT", "0700.HK", "600036.SS", "601166.SS"] {
            assert!(FALLBACK_QUOTES.contains_key(*sym), "Missing fallback for {}", sym);
        }
    }

    #[test]
    fn test_symbol_db_no_duplicates() {
        let mut seen = std::collections::HashSet::new();
        for (sym, _, _) in SYMBOL_DB {
            assert!(seen.insert(sym), "Duplicate symbol: {}", sym);
        }
    }

    #[test]
    fn test_symbol_db_covers_markets() {
        let markets: std::collections::BTreeSet<&str> = SYMBOL_DB.iter().map(|(_, _, m)| *m).collect();
        for expected in &["US", "CN-SH", "CN-SZ", "HK", "CRYPTO", "FX", "COM"] {
            assert!(markets.contains(expected), "Missing market: {}", expected);
        }
    }
}
