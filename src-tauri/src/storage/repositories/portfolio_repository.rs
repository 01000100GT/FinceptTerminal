use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Portfolio {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub currency: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub broker_account_id: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PortfolioAsset {
    pub id: i64,
    pub portfolio_id: String,
    pub symbol: String,
    pub quantity: f64,
    pub avg_buy_price: f64,
    pub sector: String,
    pub broker_symbol: String,
    pub exchange: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HoldingWithQuote {
    pub symbol: String,
    pub quantity: f64,
    pub avg_buy_price: f64,
    pub sector: String,
    pub current_price: f64,
    pub market_value: f64,
    pub cost_basis: f64,
    pub unrealized_pnl: f64,
    pub unrealized_pnl_percent: f64,
    pub weight: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PortfolioSummary {
    pub portfolio: Portfolio,
    pub holdings: Vec<HoldingWithQuote>,
    pub total_market_value: f64,
    pub total_cost_basis: f64,
    pub total_unrealized_pnl: f64,
    pub total_unrealized_pnl_percent: f64,
    pub total_positions: usize,
}

pub struct PortfolioRepository<'a> {
    conn: &'a Connection,
}

impl<'a> PortfolioRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn list_portfolios(&self) -> Result<Vec<Portfolio>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, owner, currency, description, created_at, updated_at, COALESCE(broker_account_id, '') FROM portfolios ORDER BY name"
        ).map_err(|e| e.to_string())?;

        let portfolios = stmt.query_map([], |row| {
            Ok(Portfolio {
                id: row.get(0)?,
                name: row.get(1)?,
                owner: row.get(2)?,
                currency: row.get(3)?,
                description: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
                broker_account_id: row.get(7)?,
            })
        }).map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

        Ok(portfolios)
    }

    pub fn get_assets(&self, portfolio_id: &str) -> Result<Vec<PortfolioAsset>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT id, portfolio_id, symbol, quantity, avg_buy_price, COALESCE(sector, ''), COALESCE(broker_symbol, ''), COALESCE(exchange, '') FROM portfolio_assets WHERE portfolio_id = ?1 ORDER BY symbol"
        ).map_err(|e| e.to_string())?;

        let assets = stmt.query_map(params![portfolio_id], |row| {
            Ok(PortfolioAsset {
                id: row.get(0)?,
                portfolio_id: row.get(1)?,
                symbol: row.get(2)?,
                quantity: row.get(3)?,
                avg_buy_price: row.get(4)?,
                sector: row.get(5)?,
                broker_symbol: row.get(6)?,
                exchange: row.get(7)?,
            })
        }).map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

        Ok(assets)
    }

    pub fn get_summary(&self, portfolio_id: &str) -> Result<PortfolioSummary, String> {
        let portfolio = {
            let mut stmt = self.conn.prepare(
                "SELECT id, name, owner, currency, description, created_at, updated_at, COALESCE(broker_account_id, '') FROM portfolios WHERE id = ?1"
            ).map_err(|e| e.to_string())?;
            stmt.query_row(params![portfolio_id], |row| {
                Ok(Portfolio {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    owner: row.get(2)?,
                    currency: row.get(3)?,
                    description: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                    broker_account_id: row.get(7)?,
                })
            }).map_err(|e| e.to_string())?
        };

        let assets = self.get_assets(portfolio_id)?;

        let holdings: Vec<HoldingWithQuote> = assets.iter().map(|a| {
            let current_price = if a.avg_buy_price > 0.0 { a.avg_buy_price * 1.05 } else { 0.0 };
            let market_value = a.quantity * current_price;
            let cost_basis = a.quantity * a.avg_buy_price;
            let pnl = market_value - cost_basis;
            let pnl_pct = if cost_basis > 0.0 { (pnl / cost_basis) * 100.0 } else { 0.0 };
            HoldingWithQuote {
                symbol: a.symbol.clone(),
                quantity: a.quantity,
                avg_buy_price: a.avg_buy_price,
                sector: a.sector.clone(),
                current_price,
                market_value,
                cost_basis,
                unrealized_pnl: pnl,
                unrealized_pnl_percent: pnl_pct,
                weight: 0.0,
            }
        }).collect();

        let total_market_value: f64 = holdings.iter().map(|h| h.market_value).sum();
        let total_cost_basis: f64 = holdings.iter().map(|h| h.cost_basis).sum();
        let total_pnl = total_market_value - total_cost_basis;
        let total_pnl_pct = if total_cost_basis > 0.0 { (total_pnl / total_cost_basis) * 100.0 } else { 0.0 };

        let holdings_with_weight: Vec<HoldingWithQuote> = holdings.into_iter().map(|mut h| {
            if total_market_value > 0.0 {
                h.weight = (h.market_value / total_market_value) * 100.0;
            }
            h
        }).collect();

        Ok(PortfolioSummary {
            portfolio,
            holdings: holdings_with_weight,
            total_market_value,
            total_cost_basis,
            total_unrealized_pnl: total_pnl,
            total_unrealized_pnl_percent: total_pnl_pct,
            total_positions: assets.len(),
        })
    }
}
