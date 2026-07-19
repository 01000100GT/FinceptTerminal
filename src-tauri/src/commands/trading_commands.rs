use std::sync::Arc;

use tauri::State;

use crate::trading::{BrokerInterface, MockBroker, OrderBook, OrderResult, Position, UnifiedOrder};

#[tauri::command]
pub async fn get_positions() -> Result<Vec<Position>, String> {
    let broker = MockBroker::new();
    broker.get_positions("demo").await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn place_order(
    symbol: String,
    side: String,
    quantity: f64,
    price: Option<f64>,
) -> Result<OrderResult, String> {
    let broker = MockBroker::new();
    let order = UnifiedOrder {
        symbol,
        side: if side == "buy" {
            crate::trading::OrderSide::Buy
        } else {
            crate::trading::OrderSide::Sell
        },
        order_type: if price.is_some() {
            crate::trading::OrderType::Limit
        } else {
            crate::trading::OrderType::Market
        },
        quantity,
        price,
        stop_price: None,
        time_in_force: crate::trading::TimeInForce::GTC,
        broker: "mock".into(),
        account_id: "demo".into(),
    };
    broker.place_order(&order).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_orderbook(symbol: String) -> Result<OrderBook, String> {
    let broker = MockBroker::new();
    broker.get_orderbook(&symbol).await.map_err(|e| e.to_string())
}
