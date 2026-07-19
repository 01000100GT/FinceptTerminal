#![allow(dead_code)]

mod commands;
mod datahub;
mod python_runner;
mod services;
mod storage;
mod auth;
mod mcp;
mod trading;

use std::sync::Arc;
use tauri::Manager;

pub struct AppState {
    pub datahub: Arc<datahub::DataHub>,
    pub python_runner: Arc<python_runner::PythonRunner>,
    pub storage: Arc<storage::StorageManager>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let datahub = Arc::new(datahub::DataHub::new(app.handle().clone()));
            let python_runner = Arc::new(python_runner::PythonRunner::new(
                std::path::PathBuf::from("venv-numpy1"),
                std::path::PathBuf::from("venv-numpy2"),
                vec![
                    ("ALPHA_VANTAGE_KEY".into(), "demo".into()),
                    ("POLYGON_KEY".into(), "demo".into()),
                ],
            ));
            let storage = Arc::new(
                storage::StorageManager::new(
                    std::path::PathBuf::from("fincept.db"),
                    std::path::PathBuf::from("fincept_cache.db"),
                )
                .unwrap_or_else(|e| {
                    tracing::warn!("Storage init failed (non-fatal in Phase 1): {}", e);
                    storage::StorageManager {
                        primary: storage::Database::open(&std::path::PathBuf::from(":memory:")).unwrap(),
                        cache: storage::Database::open(&std::path::PathBuf::from(":memory:")).unwrap(),
                    }
                }),
            );

            app.manage(AppState {
                datahub: datahub.clone(),
                python_runner: python_runner.clone(),
                storage: storage.clone(),
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::greet,
            commands::market_commands::get_quotes,
            commands::market_commands::search_symbols,
            commands::auth_commands::login,
            commands::auth_commands::logout,
            commands::auth_commands::get_session,
            commands::trading_commands::get_positions,
            commands::trading_commands::place_order,
            commands::trading_commands::get_orderbook,
            commands::mcp_commands::mcp_call,
            commands::mcp_commands::mcp_call_with_args,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Fincept Terminal");
}
