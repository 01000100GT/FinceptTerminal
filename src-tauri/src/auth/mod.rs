use serde::{Deserialize, Serialize};
use tracing::info;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuthState {
    pub logged_in: bool,
    pub username: Option<String>,
    pub token: Option<String>,
}

impl AuthState {
    pub fn logged_out() -> Self {
        Self {
            logged_in: false,
            username: None,
            token: None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

pub struct AuthManager;

impl AuthManager {
    pub fn new() -> Self {
        Self
    }

    pub async fn login(&self, req: &LoginRequest) -> Result<AuthState, String> {
        info!("Login attempt for user: {}", req.username);

        let dummy_token = format!("jwt_demo_token_{}_2026", req.username);

        if req.password.is_empty() {
            return Err("Password cannot be empty".into());
        }

        Ok(AuthState {
            logged_in: true,
            username: Some(req.username.clone()),
            token: Some(dummy_token),
        })
    }

    pub fn logout(&self) -> AuthState {
        AuthState::logged_out()
    }
}
