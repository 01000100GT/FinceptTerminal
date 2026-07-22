use serde::Deserialize;
use serde_json::Value;

/// Infra 层 DTO，承载 daemon batch_all 原始响应。
/// 字段使用 `Vec<serde_json::Value>` 不绑定领域类型，
/// 由上层 Consumer 自行转换为领域模型。
#[derive(Debug, Deserialize)]
pub struct MarketSnapshot {
    #[serde(default)]
    pub quotes: Vec<Value>,
    #[serde(default)]
    pub sparklines: Vec<Value>,
    #[serde(default)]
    pub histories: Vec<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_full_snapshot() {
        let json = serde_json::json!({
            "quotes": [{"symbol": "AAPL", "price": 150.0}],
            "sparklines": [{"symbol": "AAPL", "data": [149.0, 150.0]}],
            "histories": [{"symbol": "AAPL", "period": "6mo", "points": [{"close": 148.0}]}]
        });
        let snapshot: MarketSnapshot = serde_json::from_value(json).unwrap();
        assert_eq!(snapshot.quotes.len(), 1);
        assert_eq!(snapshot.sparklines.len(), 1);
        assert_eq!(snapshot.histories.len(), 1);
    }

    #[test]
    fn test_deserialize_empty_snapshot() {
        let json = serde_json::json!({});
        let snapshot: MarketSnapshot = serde_json::from_value(json).unwrap();
        assert!(snapshot.quotes.is_empty());
        assert!(snapshot.sparklines.is_empty());
        assert!(snapshot.histories.is_empty());
    }

    #[test]
    fn test_deserialize_partial_snapshot() {
        let json = serde_json::json!({
            "quotes": [{"symbol": "AAPL"}]
        });
        let snapshot: MarketSnapshot = serde_json::from_value(json).unwrap();
        assert_eq!(snapshot.quotes.len(), 1);
        assert!(snapshot.sparklines.is_empty());
        assert!(snapshot.histories.is_empty());
    }
}
