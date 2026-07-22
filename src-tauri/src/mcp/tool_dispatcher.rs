use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub category: Option<String>,
    pub is_destructive: bool,
}

pub type ToolFn = Arc<dyn Fn(&Value) -> Pin<Box<dyn Future<Output = Result<Value, String>> + Send>> + Send + Sync>;

pub struct ToolDispatcher {
    tools: HashMap<String, ToolEntry>,
}

struct ToolEntry {
    definition: ToolDefinition,
    handler: ToolFn,
}

impl ToolDispatcher {
    pub fn new() -> Self {
        let mut dispatcher = Self {
            tools: HashMap::new(),
        };
        dispatcher.register_builtin_tools();
        dispatcher
    }

    fn register_builtin_tools(&mut self) {
        self.register_tool(
            "get_market_quote",
            "Get current market quote for a symbol",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string", "description": "Stock symbol (e.g. AAPL)" }
                },
                "required": ["symbol"]
            }),
            Some("market".into()), false,
            Arc::new(|params| {
                let symbol = params.get("symbol").and_then(|v| v.as_str()).unwrap_or("UNKNOWN").to_string();
                Box::pin(async move { Ok(serde_json::json!({"text": format!("Quote for {}: $210.30 (+0.32%)", symbol)})) })
            }),
        );

        self.register_tool(
            "search_symbols",
            "Search for stock symbols by query",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search query" }
                },
                "required": ["query"]
            }),
            Some("market".into()), false,
            Arc::new(|params| {
                let query = params.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let results = match query.to_uppercase().as_str() {
                    "AAPL" | "A" => "AAPL, AMZN, AMD, ADBE",
                    "TSLA" | "T" => "TSLA, TSM",
                    "GOOG" | "G" => "GOOGL, GOOG, GS",
                    "MSFT" | "M" => "MSFT, META",
                    "NVDA" | "N" => "NVDA, NFLX",
                    _ => "No results found",
                };
                let results = results.to_string();
                Box::pin(async move { Ok(serde_json::json!({"text": format!("Results: {}", results)})) })
            }),
        );

        self.register_tool(
            "get_portfolio_summary",
            "Get a summary of the user's investment portfolio",
            serde_json::json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
            Some("portfolio".into()), false,
            Arc::new(|_params| Box::pin(async { Ok(serde_json::json!({"text": "Portfolio: AAPL +$2,980 (16.5%), TSLA +$790 (6.3%), NVDA +$2,265 (31.7%), MSFT +$1,530 (6.7%)"})) })),
        );

        self.register_tool(
            "get_news_headlines",
            "Get latest financial news headlines",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "count": { "type": "integer", "description": "Number of headlines (default 5)" }
                },
                "required": []
            }),
            Some("news".into()), false,
            Arc::new(|_params| Box::pin(async { Ok(serde_json::json!({"text": "1. Fed Holds Rates Steady\n2. Apple Reports Record Q3\n3. Tesla Deliveries Beat Estimates\n4. NVIDIA Announces New AI Chip\n5. Bitcoin Breaks $100K"})) })),
        );
    }

    pub fn register_tool(
        &mut self,
        name: &str,
        description: &str,
        input_schema: Value,
        category: Option<String>,
        is_destructive: bool,
        handler: ToolFn,
    ) {
        self.tools.insert(
            name.to_string(),
            ToolEntry {
                definition: ToolDefinition {
                    name: name.to_string(),
                    description: description.to_string(),
                    input_schema,
                    category,
                    is_destructive,
                },
                handler,
            },
        );
    }

    pub fn list_tools(&self) -> Vec<ToolDefinition> {
        self.tools
            .values()
            .map(|entry| entry.definition.clone())
            .collect()
    }

    pub async fn call_tool(&self, name: &str, args: Value) -> Result<Value, String> {
        match self.tools.get(name) {
            Some(entry) => (entry.handler)(&args).await,
            None => Err(format!("Tool not found: {}", name)),
        }
    }
}
