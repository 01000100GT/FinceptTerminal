use super::domain::{CanonicalSymbol, Quote, QuoteProviderError};
use super::port::QuoteProvider;

pub struct QuoteProviderRouter {
    providers: Vec<Box<dyn QuoteProvider>>,
}

impl QuoteProviderRouter {
    pub fn new(providers: Vec<Box<dyn QuoteProvider>>) -> Self {
        Self { providers }
    }

    pub fn provider_symbol(
        &self,
        provider: &str,
        symbol: &CanonicalSymbol,
    ) -> Result<String, QuoteProviderError> {
        symbol.provider_symbol(provider)
    }

    pub fn get_quote(&self, symbol: &CanonicalSymbol) -> Result<Quote, QuoteProviderError> {
        for provider in &self.providers {
            match provider.get_quote(symbol) {
                Ok(quote) => return quote.validate().map(|_| quote),
                Err(QuoteProviderError::ProviderUnavailable(_)) => continue,
                Err(error) => return Err(error),
            }
        }
        Err(QuoteProviderError::AllProvidersFailed)
    }
}
