#![allow(dead_code)]

mod commands;
mod datahub;
mod python_runner;
mod services;
mod storage;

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
                Vec::new(),
            ));
            let storage = Arc::new(storage::StorageManager::new(
                std::path::PathBuf::from("fincept.db"),
                std::path::PathBuf::from("fincept_cache.db"),
            )?);

            app.manage(AppState {
                datahub,
                python_runner,
                storage,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::greet,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Fincept Terminal");
}
