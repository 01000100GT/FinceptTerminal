use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Error, Debug, Serialize, Deserialize, Clone)]
pub enum TradingError {
    #[error("Order rejected: {0}")]
    Rejected(String),
    #[error("Insufficient funds")]
    InsufficientFunds,
    #[error("Position not found")]
    PositionNotFound,
    #[error("Broker error: {0}")]
    Broker(String),
    #[error("Network error: {0}")]
    Network(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnifiedOrder {
    pub symbol: String,
    pub side: OrderSide,
    pub order_type: OrderType,
    pub quantity: f64,
    pub price: Option<f64>,
    pub stop_price: Option<f64>,
    pub time_in_force: TimeInForce,
    pub broker: String,
    pub account_id: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum OrderType {
    Market,
    Limit,
    Stop,
    StopLimit,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum TimeInForce {
    Day,
    GTC,
    IOC,
    FOK,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OrderResult {
    pub order_id: String,
    pub broker_order_id: String,
    pub status: OrderStatus,
    pub filled_qty: f64,
    pub avg_price: f64,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum OrderStatus {
    Pending,
    Accepted,
    PartiallyFilled,
    Filled,
    Cancelled,
    Rejected,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Position {
    pub symbol: String,
    pub quantity: f64,
    pub entry_price: f64,
    pub current_price: f64,
    pub pnl: f64,
    pub pnl_percent: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OrderBookLevel {
    pub price: f64,
    pub quantity: f64,
    pub orders: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OrderBook {
    pub symbol: String,
    pub bids: Vec<OrderBookLevel>,
    pub asks: Vec<OrderBookLevel>,
    pub timestamp: i64,
}
