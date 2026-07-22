use super::domain::{CanonicalSymbol, Quote, QuoteProviderError};

pub trait QuoteProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn get_quote(&self, symbol: &CanonicalSymbol) -> Result<Quote, QuoteProviderError>;
}
