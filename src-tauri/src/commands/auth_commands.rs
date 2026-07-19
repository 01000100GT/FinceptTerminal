use crate::auth::{AuthManager, AuthState, LoginRequest};

#[tauri::command]
pub async fn login(username: String, password: String) -> Result<AuthState, String> {
    let auth = AuthManager::new();
    let req = LoginRequest { username, password };
    auth.login(&req).await
}

#[tauri::command]
pub async fn logout() -> AuthState {
    let auth = AuthManager::new();
    auth.logout()
}

#[tauri::command]
pub async fn get_session() -> AuthState {
    AuthState::logged_out()
}
