pub mod auth_commands;
pub mod market_commands;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {}! Fincept Terminal Tauri backend is running.", name)
}
