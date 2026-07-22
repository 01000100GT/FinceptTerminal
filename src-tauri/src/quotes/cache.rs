use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::Arc;

use super::cooldown::{Clock, SystemClock};
use super::domain::Quote;

pub struct QuoteCache {
    pub(crate) entries: Mutex<HashMap<String, Quote>>,
    pub(crate) fresh_ttl_secs: u64,
    pub(crate) clock: Arc<dyn Clock>,
}

impl QuoteCache {
    pub fn new(fresh_ttl_secs: u64) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            fresh_ttl_secs,
            clock: Arc::new(SystemClock),
        }
    }

    pub fn store(&self, quotes: &[Quote]) {
        let mut entries = self.entries.lock().unwrap();
        for quote in quotes {
            entries.insert(quote.symbol.as_str().to_string(), quote.clone());
        }
    }

    pub fn get_fresh(&self, symbol: &str) -> Option<Quote> {
        let entries = self.entries.lock().unwrap();
        let quote = entries.get(symbol)?;
        let now = self.clock.now();
        let ts = quote.timestamp as u64;
        if now.saturating_sub(ts) <= self.fresh_ttl_secs {
            Some(quote.clone())
        } else {
            None
        }
    }

    pub fn get_stale(&self, symbol: &str) -> Option<Quote> {
        let entries = self.entries.lock().unwrap();
        entries.get(symbol).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quotes::domain::{AssetType, CanonicalSymbol, Market};
    use crate::quotes::cooldown::Clock;
    use std::sync::Mutex;

    struct FixedClock(u64);
    impl Clock for FixedClock {
        fn now(&self) -> u64 { self.0 }
    }

    fn make_quote(symbol: &str, price: f64, timestamp: i64) -> Quote {
        Quote {
            symbol: CanonicalSymbol::new(symbol).unwrap(),
            market: Market::Us,
            asset_type: AssetType::Equity,
            price,
            bid: None,
            ask: None,
            volume: Some(1000.0),
            timestamp,
        }
    }

    #[test]
    fn store_and_get_fresh() {
        let cache = QuoteCache {
            entries: Mutex::new(HashMap::new()),
            fresh_ttl_secs: 30,
            clock: Arc::new(FixedClock(100)),
        };
        let q = make_quote("AAPL", 150.0, 100);
        cache.store(&[q.clone()]);
        let result = cache.get_fresh("AAPL");
        assert!(result.is_some());
        assert_eq!(result.unwrap().price, 150.0);
    }

    #[test]
    fn get_fresh_returns_none_for_stale() {
        let cache = QuoteCache {
            entries: Mutex::new(HashMap::new()),
            fresh_ttl_secs: 30,
            clock: Arc::new(FixedClock(500)),
        };
        let q = make_quote("AAPL", 150.0, 100);
        cache.store(&[q]);
        assert!(cache.get_fresh("AAPL").is_none());
    }

    #[test]
    fn get_stale_returns_even_stale() {
        let cache = QuoteCache {
            entries: Mutex::new(HashMap::new()),
            fresh_ttl_secs: 30,
            clock: Arc::new(FixedClock(500)),
        };
        let q = make_quote("AAPL", 150.0, 100);
        cache.store(&[q]);
        let result = cache.get_stale("AAPL");
        assert!(result.is_some());
        assert_eq!(result.unwrap().price, 150.0);
    }

    #[test]
    fn store_overwrites_existing() {
        let cache = QuoteCache {
            entries: Mutex::new(HashMap::new()),
            fresh_ttl_secs: 30,
            clock: Arc::new(FixedClock(200)),
        };
        let q1 = make_quote("AAPL", 150.0, 100);
        let q2 = make_quote("AAPL", 155.0, 200);
        cache.store(&[q1]);
        cache.store(&[q2]);
        let result = cache.get_fresh("AAPL");
        assert_eq!(result.unwrap().price, 155.0);
    }
}
