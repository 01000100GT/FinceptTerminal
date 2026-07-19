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

    pub fn handle_request(&self, request: McpRequest) -> McpResponse {
        match request.method.as_str() {
            "tools/list" => self.handle_tools_list(request.id),
            "tools/call" => self.handle_tools_call(request.id, request.params),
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

    fn handle_tools_call(&self, id: u64, params: Option<Value>) -> McpResponse {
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

        match self.dispatcher.call_tool(name, args) {
            Ok(result) => McpResponse {
                jsonrpc: "2.0".into(),
                id,
                result: Some(serde_json::json!({ "content": [{ "type": "text", "text": result }] })),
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
