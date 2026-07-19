use crate::mcp::{McpRequest, McpResponse, McpService};

#[tauri::command]
pub fn mcp_call(jsonrpc: String, id: u64, method: String) -> McpResponse {
    let service = McpService::new();
    let request = McpRequest {
        jsonrpc,
        id,
        method,
        params: None,
    };
    service.handle_request(request)
}

#[tauri::command]
pub fn mcp_call_with_args(
    jsonrpc: String,
    id: u64,
    method: String,
    params: String,
) -> McpResponse {
    let service = McpService::new();
    let parsed_params = serde_json::from_str(&params).ok();
    let request = McpRequest {
        jsonrpc,
        id,
        method,
        params: parsed_params,
    };
    service.handle_request(request)
}
