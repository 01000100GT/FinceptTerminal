use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostics {
    pub provider_name: String,
    pub error: String,
    pub timestamp: u64,
}

impl Diagnostics {
    pub fn new(provider_name: impl Into<String>, error: impl Into<String>, timestamp: u64) -> Self {
        Self {
            provider_name: provider_name.into(),
            error: error.into(),
            timestamp,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_creates_with_given_values() {
        let d = Diagnostics::new("yfinance", "timeout", 1700000000);
        assert_eq!(d.provider_name, "yfinance");
        assert_eq!(d.error, "timeout");
        assert_eq!(d.timestamp, 1700000000);
    }

    #[test]
    fn diagnostics_serializes_to_json() {
        let d = Diagnostics::new("akshare", "rate limited", 1700000000);
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(json["provider_name"], "akshare");
        assert_eq!(json["error"], "rate limited");
        assert_eq!(json["timestamp"], 1700000000);
    }
}
