use super::async_port::AsyncQuoteProvider;
use super::cooldown::{Clock, InMemoryProviderCooldown, ProviderCooldown, SystemClock};
use super::domain::{CanonicalSymbol, Quote, QuoteProviderError};
use std::sync::Arc;

pub struct AsyncQuoteProviderRouter {
    providers: Vec<Box<dyn AsyncQuoteProvider>>,
    clock: Arc<dyn Clock>,
    cooldown: Arc<dyn ProviderCooldown>,
}

impl AsyncQuoteProviderRouter {
    pub fn new(providers: Vec<Box<dyn AsyncQuoteProvider>>) -> Self {
        Self::with_dependencies(providers, Arc::new(SystemClock), Arc::new(InMemoryProviderCooldown::default()))
    }

    pub fn with_dependencies(
        providers: Vec<Box<dyn AsyncQuoteProvider>>,
        clock: Arc<dyn Clock>,
        cooldown: Arc<dyn ProviderCooldown>,
    ) -> Self {
        Self { providers, clock, cooldown }
    }

    pub async fn get_quotes(&self, symbols: &[CanonicalSymbol]) -> Result<Vec<Quote>, QuoteProviderError> {
        let requested = unique_symbols(symbols);
        let mut pending = requested.clone();
        let mut quotes = Vec::with_capacity(requested.len());

        for provider in &self.providers {
            if pending.is_empty() {
                break;
            }

            let now = self.clock.now();
            if self.cooldown.is_cooling_down(provider.name(), now) {
                continue;
            }

            let batch = match provider.get_quotes(&pending).await {
                Ok(batch) => batch,
                Err(error) => {
                    if let Some(duration) = error.cooldown_seconds() {
                        self.cooldown.record_failure(provider.name(), now, duration);
                        continue;
                    }
                    return Err(error);
                }
            };

            let mut accepted = Vec::new();
            for quote in batch {
                if !pending.iter().any(|symbol| symbol == &quote.symbol)
                    || accepted.iter().any(|item: &Quote| item.symbol == quote.symbol)
                {
                    continue;
                }
                if quote.validate().is_ok() {
                    accepted.push(quote);
                }
            }

            for quote in accepted {
                pending.retain(|symbol| symbol != &quote.symbol);
                quotes.push(quote);
            }
        }

        if pending.is_empty() {
            quotes.sort_by_key(|quote| requested.iter().position(|symbol| symbol == &quote.symbol));
            Ok(quotes)
        } else {
            Err(QuoteProviderError::AllProvidersFailed)
        }
    }
}

fn unique_symbols(symbols: &[CanonicalSymbol]) -> Vec<CanonicalSymbol> {
    symbols.iter().fold(Vec::new(), |mut unique, symbol| {
        if !unique.iter().any(|item| item == symbol) {
            unique.push(symbol.clone());
        }
        unique
    })
}
