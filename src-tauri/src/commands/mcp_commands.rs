use crate::mcp::{McpRequest, McpResponse};

#[tauri::command]
pub async fn mcp_call(jsonrpc: String, id: u64, method: String, state: tauri::State<'_, crate::AppState>) -> Result<McpResponse, String> {
    let service = state.mcp_service.clone();
    let request = McpRequest {
        jsonrpc,
        id,
        method,
        params: None,
    };
    Ok(service.handle_request(request).await)
}

#[tauri::command]
pub async fn mcp_call_with_args(
    jsonrpc: String,
    id: u64,
    method: String,
    params: String,
    state: tauri::State<'_, crate::AppState>,
) -> Result<McpResponse, String> {
    let service = state.mcp_service.clone();
    let parsed_params = serde_json::from_str(&params).ok();
    let request = McpRequest {
        jsonrpc,
        id,
        method,
        params: parsed_params,
    };
    Ok(service.handle_request(request).await)
}
