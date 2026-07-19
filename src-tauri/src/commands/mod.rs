#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {}! Fincept Terminal Tauri backend is running.", name)
}
