use async_trait::async_trait;

use super::domain::{CanonicalSymbol, Quote, QuoteProviderError};

#[async_trait]
pub trait AsyncQuoteProvider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn get_quotes(&self, symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError>;
}

#[async_trait]
pub trait PythonQuoteBatchClient: Send + Sync {
    async fn batch_quotes(&self, symbols: &[String]) -> Result<Vec<Quote>, QuoteProviderError>;
}

#[async_trait]
pub trait AkshareQuoteBatchPort: Send + Sync {
    async fn batch_quotes(&self, symbols: &[String]) -> Result<Vec<Quote>, QuoteProviderError>;
}
