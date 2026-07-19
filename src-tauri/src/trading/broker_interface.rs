use async_trait::async_trait;

use super::trading_types::*;

#[async_trait]
pub trait BrokerInterface: Send + Sync {
    fn broker_id(&self) -> &'static str;
    fn broker_name(&self) -> &'static str;

    async fn place_order(&self, order: &UnifiedOrder) -> Result<OrderResult, TradingError>;
    async fn cancel_order(&self, account_id: &str, order_id: &str) -> Result<(), TradingError>;
    async fn get_positions(&self, account_id: &str) -> Result<Vec<Position>, TradingError>;
    async fn get_orderbook(&self, symbol: &str) -> Result<OrderBook, TradingError>;
    async fn get_orders(&self, account_id: &str) -> Result<Vec<OrderResult>, TradingError>;
}
