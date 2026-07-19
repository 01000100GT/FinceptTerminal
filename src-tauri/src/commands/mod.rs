pub mod auth_commands;
pub mod market_commands;
pub mod mcp_commands;
pub mod news_commands;
pub mod portfolio_commands;
pub mod trading_commands;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {}! Fincept Terminal Tauri backend is running.", name)
}
