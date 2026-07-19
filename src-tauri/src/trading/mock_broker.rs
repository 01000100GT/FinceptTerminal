use async_trait::async_trait;
use chrono::Utc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use super::broker_interface::BrokerInterface;
use super::trading_types::*;

pub struct MockBroker {
    order_counter: AtomicU64,
    positions: Mutex<Vec<Position>>,
    orders: Mutex<Vec<OrderResult>>,
}

impl MockBroker {
    pub fn new() -> Self {
        Self {
            order_counter: AtomicU64::new(1),
            positions: Mutex::new(vec![
                Position {
                    symbol: "AAPL".into(),
                    quantity: 100.0,
                    entry_price: 180.50,
                    current_price: 210.30,
                    pnl: 2980.0,
                    pnl_percent: 16.5,
                },
                Position {
                    symbol: "TSLA".into(),
                    quantity: 50.0,
                    entry_price: 250.00,
                    current_price: 265.80,
                    pnl: 790.0,
                    pnl_percent: 6.3,
                },
            ]),
            orders: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl BrokerInterface for MockBroker {
    fn broker_id(&self) -> &'static str {
        "mock"
    }

    fn broker_name(&self) -> &'static str {
        "Mock Broker (Demo)"
    }

    async fn place_order(&self, order: &UnifiedOrder) -> Result<OrderResult, TradingError> {
        let id = self.order_counter.fetch_add(1, Ordering::SeqCst);
        let result = OrderResult {
            order_id: format!("mock-{}", id),
            broker_order_id: format!("brk-{}", id),
            status: OrderStatus::Accepted,
            filled_qty: 0.0,
            avg_price: order.price.unwrap_or(0.0),
            created_at: Utc::now().to_rfc3339(),
        };

        self.orders.lock().map_err(|_| {
            TradingError::Broker("Lock error".into())
        })?.push(result.clone());

        Ok(result)
    }

    async fn cancel_order(&self, _account_id: &str, order_id: &str) -> Result<(), TradingError> {
        let mut orders = self.orders.lock().map_err(|_| {
            TradingError::Broker("Lock error".into())
        })?;
        if let Some(order) = orders.iter_mut().find(|o| o.order_id == order_id) {
            order.status = OrderStatus::Cancelled;
            Ok(())
        } else {
            Err(TradingError::PositionNotFound)
        }
    }

    async fn get_positions(&self, _account_id: &str) -> Result<Vec<Position>, TradingError> {
        let positions = self.positions.lock().map_err(|_| {
            TradingError::Broker("Lock error".into())
        })?;
        Ok(positions.clone())
    }

    async fn get_orderbook(&self, _symbol: &str) -> Result<OrderBook, TradingError> {
        Ok(OrderBook {
            symbol: _symbol.into(),
            bids: vec![
                OrderBookLevel { price: 210.00, quantity: 1000.0, orders: 5 },
                OrderBookLevel { price: 209.80, quantity: 2000.0, orders: 8 },
                OrderBookLevel { price: 209.50, quantity: 1500.0, orders: 6 },
            ],
            asks: vec![
                OrderBookLevel { price: 210.30, quantity: 800.0, orders: 4 },
                OrderBookLevel { price: 210.50, quantity: 1800.0, orders: 7 },
                OrderBookLevel { price: 210.80, quantity: 1200.0, orders: 5 },
            ],
            timestamp: chrono::Utc::now().timestamp(),
        })
    }

    async fn get_orders(&self, _account_id: &str) -> Result<Vec<OrderResult>, TradingError> {
        let orders = self.orders.lock().map_err(|_| {
            TradingError::Broker("Lock error".into())
        })?;
        Ok(orders.clone())
    }
}
