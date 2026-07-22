use super::domain::{CanonicalSymbol, Quote, QuoteProviderError};

pub trait IFindMcpClient: Send + Sync {
    fn get_quote(&self, symbol: &CanonicalSymbol) -> Result<Quote, QuoteProviderError>;
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct IFindConfig {
    enabled: bool,
}

impl IFindConfig {
    pub fn disabled() -> Self {
        Self { enabled: false }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

pub struct DisabledIFindMcpClient;

impl IFindMcpClient for DisabledIFindMcpClient {
    fn get_quote(&self, _symbol: &CanonicalSymbol) -> Result<Quote, QuoteProviderError> {
        Err(QuoteProviderError::ProviderUnavailable(
            "ifind disabled".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockIFindMcpClient {
        result: Result<Quote, QuoteProviderError>,
    }

    impl IFindMcpClient for MockIFindMcpClient {
        fn get_quote(&self, _symbol: &CanonicalSymbol) -> Result<Quote, QuoteProviderError> {
            self.result.clone()
        }
    }

    fn quote() -> Quote {
        Quote {
            symbol: CanonicalSymbol::new("601166.SH").unwrap(),
            market: super::super::domain::Market::China,
            asset_type: super::super::domain::AssetType::Equity,
            price: 12.5,
            bid: Some(12.4),
            ask: Some(12.6),
            volume: Some(100.0),
            timestamp: 1,
        }
    }

    #[test]
    fn config_is_disabled_by_default() {
        assert!(!IFindConfig::default().is_enabled());
        assert_eq!(IFindConfig::disabled(), IFindConfig::default());
    }

    #[test]
    fn disabled_client_never_returns_quote() {
        let symbol = CanonicalSymbol::new("601166.SH").unwrap();
        let client = DisabledIFindMcpClient;

        assert_eq!(
            client.get_quote(&symbol),
            Err(QuoteProviderError::ProviderUnavailable(
                "ifind disabled".into()
            ))
        );
    }

    #[test]
    fn mock_client_returns_configured_quote() {
        let expected = quote();
        let symbol = expected.symbol.clone();
        let client = MockIFindMcpClient {
            result: Ok(expected.clone()),
        };

        assert_eq!(client.get_quote(&symbol), Ok(expected));
    }

    #[test]
    fn mock_client_preserves_classified_error() {
        let symbol = CanonicalSymbol::new("601166.SH").unwrap();
        let error = QuoteProviderError::ProviderUnavailable("mock unavailable".into());
        let client = MockIFindMcpClient {
            result: Err(error.clone()),
        };

        assert_eq!(client.get_quote(&symbol), Err(error));
    }
}
