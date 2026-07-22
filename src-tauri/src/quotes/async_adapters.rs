use async_trait::async_trait;

use super::async_port::{AkshareQuoteBatchPort, AsyncQuoteProvider, PythonQuoteBatchClient};
use super::domain::{CanonicalSymbol, Quote, QuoteProviderError};

pub struct PythonQuoteProvider<C> {
    client: C,
}

impl<C> PythonQuoteProvider<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }
}

#[async_trait]
impl<C> AsyncQuoteProvider for PythonQuoteProvider<C>
where
    C: PythonQuoteBatchClient,
{
    fn name(&self) -> &'static str {
        "python"
    }

    async fn get_quotes(&self, symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
        self.client
            .batch_quotes(&symbols.iter().map(ToString::to_string).collect::<Vec<_>>())
            .await
    }
}

pub struct AkshareQuoteProvider<C> {
    client: C,
}

impl<C> AkshareQuoteProvider<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }
}

#[async_trait]
impl<C> AsyncQuoteProvider for AkshareQuoteProvider<C>
where
    C: AkshareQuoteBatchPort,
{
    fn name(&self) -> &'static str {
        "akshare"
    }

    async fn get_quotes(&self, symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
        self.client
            .batch_quotes(&symbols.iter().map(ToString::to_string).collect::<Vec<_>>())
            .await
    }
}
