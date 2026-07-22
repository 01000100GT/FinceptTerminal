use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct CanonicalSymbol(String);

impl CanonicalSymbol {
    pub fn new(value: impl Into<String>) -> Result<Self, QuoteProviderError> {
        let original = value.into();
        let value = original.to_ascii_uppercase();
        if value.is_empty() || value.chars().any(char::is_whitespace) {
            return Err(QuoteProviderError::InvalidSymbol(original));
        }
        let value = if let Some(symbol) = value.strip_suffix(".SS") {
            format!("{symbol}.SH")
        } else {
            value
        };
        if !Self::is_supported(&value) {
            return Err(QuoteProviderError::InvalidSymbol(value));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn provider_symbol(&self, provider: &str) -> Result<String, QuoteProviderError> {
        match provider.to_ascii_lowercase().as_str() {
            "python" | "yfinance" => Ok(self.0.replace(".SH", ".SS")),
            "akshare" => match self.0.rsplit_once('.') {
                Some((code, "SH")) => Ok(format!("sh{code}")),
                Some((code, "SZ")) => Ok(format!("sz{code}")),
                _ => Ok(self.0.clone()),
            },
            "ifind" => Ok(self.0.clone()),
            _ => Err(QuoteProviderError::UnsupportedProvider(provider.into())),
        }
    }

    fn is_supported(value: &str) -> bool {
        if value.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '^'))
            && value.chars().any(|ch| ch.is_ascii_alphabetic() || ch == '^')
        {
            return true;
        }
        let Some((code, exchange)) = value.rsplit_once('.') else {
            return false;
        };
        let code_length = match exchange {
            "SH" | "SZ" => 6,
            "HK" | "T" => 4,
            _ => return false,
        };
        code.len() == code_length && code.chars().all(|ch| ch.is_ascii_digit())
    }
}

impl fmt::Display for CanonicalSymbol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Market {
    Us,
    China,
    HongKong,
    Japan,
    Crypto,
    Other(String),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum AssetType {
    Equity,
    Etf,
    Fund,
    Index,
    Bond,
    Currency,
    Crypto,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    pub symbol: CanonicalSymbol,
    pub market: Market,
    pub asset_type: AssetType,
    pub price: f64,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub volume: Option<f64>,
    pub timestamp: i64,
}

impl Quote {
    pub fn validate(&self) -> Result<QuoteQuality, QuoteProviderError> {
        if !self.price.is_finite() || self.price <= 0.0 {
            return Err(QuoteProviderError::InvalidPrice(self.symbol.to_string()));
        }
        if self.bid.is_some_and(|value| !value.is_finite() || value < 0.0)
            || self.ask.is_some_and(|value| !value.is_finite() || value < 0.0)
            || self.volume.is_some_and(|value| !value.is_finite() || value < 0.0)
        {
            return Err(QuoteProviderError::InvalidMetrics(self.symbol.to_string()));
        }
        if self.timestamp <= 0 {
            return Err(QuoteProviderError::InvalidTimestamp(self.symbol.to_string()));
        }
        if let (Some(bid), Some(ask)) = (self.bid, self.ask) {
            if bid > ask {
                return Err(QuoteProviderError::CrossedMarket(self.symbol.to_string()));
            }
        }
        Ok(QuoteQuality::Valid)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QuoteQuality {
    Valid,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum QuoteProviderError {
    #[error("invalid symbol: {0}")]
    InvalidSymbol(String),
    #[error("invalid price for symbol: {0}")]
    InvalidPrice(String),
    #[error("invalid quote metrics for symbol: {0}")]
    InvalidMetrics(String),
    #[error("invalid timestamp for symbol: {0}")]
    InvalidTimestamp(String),
    #[error("crossed market for symbol: {0}")]
    CrossedMarket(String),
    #[error("provider unavailable: {0}")]
    ProviderUnavailable(String),
    #[error("rate limited: {0}")]
    RateLimited(String),
    #[error("authentication failed: {0}")]
    Authentication(String),
    #[error("entitlement denied: {0}")]
    Entitlement(String),
    #[error("provider timeout: {0}")]
    Timeout(String),
    #[error("service unavailable: {0}")]
    ServiceUnavailable(String),
    #[error("unsupported provider: {0}")]
    UnsupportedProvider(String),
    #[error("all quote providers failed")]
    AllProvidersFailed,
}

impl QuoteProviderError {
    pub fn cooldown_seconds(&self) -> Option<u64> {
        match self {
            Self::RateLimited(_) => Some(60),
            Self::Authentication(_) => Some(300),
            Self::Entitlement(_) => Some(300),
            Self::Timeout(_) => Some(30),
            Self::ProviderUnavailable(_) | Self::ServiceUnavailable(_) => Some(30),
            _ => None,
        }
    }
}
