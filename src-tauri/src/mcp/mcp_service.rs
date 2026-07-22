use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::tool_dispatcher::ToolDispatcher;

#[derive(Debug, Serialize, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: u64,
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<McpError>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct McpError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

pub struct McpService {
    dispatcher: ToolDispatcher,
}

impl McpService {
    pub fn new() -> Self {
        Self {
            dispatcher: ToolDispatcher::new(),
        }
    }

    pub fn register_news_tools(&mut self, service: std::sync::Arc<crate::services::news_rss_service::NewsRssService>, storage: std::sync::Arc<crate::storage::StorageManager>) {
        super::tools::news_tools::register_news_tools(&mut self.dispatcher, service, storage);
    }

    pub fn register_news_analyzer_tool(&mut self, analyzer: std::sync::Arc<dyn crate::services::news_analyzer::NewsAnalyzer>) {
        super::tools::news_tools::register_news_analyzer_tool(&mut self.dispatcher, analyzer);
    }

    pub async fn handle_request(&self, request: McpRequest) -> McpResponse {
        match request.method.as_str() {
            "tools/list" => self.handle_tools_list(request.id),
            "tools/call" => self.handle_tools_call(request.id, request.params).await,
            "ping" => McpResponse {
                jsonrpc: "2.0".into(),
                id: request.id,
                result: Some(Value::Null),
                error: None,
            },
            _ => McpResponse {
                jsonrpc: "2.0".into(),
                id: request.id,
                result: None,
                error: Some(McpError {
                    code: -32601,
                    message: format!("Method not found: {}", request.method),
                    data: None,
                }),
            },
        }
    }

    fn handle_tools_list(&self, id: u64) -> McpResponse {
        let tools = self.dispatcher.list_tools();
        McpResponse {
            jsonrpc: "2.0".into(),
            id,
            result: Some(serde_json::json!({ "tools": tools })),
            error: None,
        }
    }

    async fn handle_tools_call(&self, id: u64, params: Option<Value>) -> McpResponse {
        let params = match params {
            Some(p) => p,
            None => {
                return McpResponse {
                    jsonrpc: "2.0".into(),
                    id,
                    result: None,
                    error: Some(McpError {
                        code: -32602,
                        message: "Missing params".into(),
                        data: None,
                    }),
                }
            }
        };

        let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let args = params.get("arguments").cloned().unwrap_or(Value::Null);

        match self.dispatcher.call_tool(name, args).await {
            Ok(result) => McpResponse {
                jsonrpc: "2.0".into(),
                id,
                result: Some(serde_json::json!({ "content": [{ "type": "text", "text": serde_json::to_string(&result).unwrap_or_default() }] })),
                error: None,
            },
            Err(e) => McpResponse {
                jsonrpc: "2.0".into(),
                id,
                result: None,
                error: Some(McpError {
                    code: -32603,
                    message: e,
                    data: None,
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn async_tool_call_returns_structured_json_text() {
        let service = McpService::new();
        let response = service.handle_request(McpRequest {
            jsonrpc: "2.0".into(),
            id: 1,
            method: "tools/call".into(),
            params: Some(serde_json::json!({"name": "get_market_quote", "arguments": {"symbol": "AAPL"}})),
        }).await;
        let text = response.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        assert!(text.contains("AAPL"));
        assert!(serde_json::from_str::<Value>(&text).is_ok());
    }

    #[tokio::test]
    async fn tools_list_contains_metadata() {
        let service = McpService::new();
        let response = service.handle_request(McpRequest { jsonrpc: "2.0".into(), id: 1, method: "tools/list".into(), params: None }).await;
        let tool = &response.result.unwrap()["tools"][0];
        assert!(tool.get("category").is_some());
        assert!(tool.get("is_destructive").is_some());
    }

    #[tokio::test]
    async fn missing_tool_params_returns_invalid_params() {
        let service = McpService::new();
        let response = service.handle_request(McpRequest { jsonrpc: "2.0".into(), id: 1, method: "tools/call".into(), params: None }).await;
        assert_eq!(response.error.unwrap().code, -32602);
    }
}
