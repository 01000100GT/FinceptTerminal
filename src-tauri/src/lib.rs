#![allow(dead_code)]

mod commands;
mod datahub;
mod python_runner;
mod services;
mod storage;
mod auth;
mod mcp;
mod trading;
mod quotes;

use std::sync::Arc;
use tauri::Manager;

use services::market_data_service::MarketDataService;
use services::news_rss_service::NewsRssService;
use services::news_python_sources::NewsPythonSource;
use services::news_analyzer::{NewsAnalyzer, PythonNewsAnalyzer};
use python_runner::daemon::DaemonClient;
use python_runner::runtime::{RuntimeCandidates, resolve_runtime};

pub struct AppState {
    pub datahub: Arc<datahub::DataHub>,
    pub python_runner: Arc<python_runner::PythonRunner>,
    pub quote_provider_router: Arc<quotes::AsyncQuoteProviderRouter>,
    pub storage: Arc<storage::StorageManager>,
    pub news_service: Arc<NewsRssService>,
    pub mcp_service: Arc<mcp::McpService>,
    pub news_analyzer: Arc<dyn NewsAnalyzer>,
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
            
            // Resolve Python runtime
            let project_root = std::env::current_dir()
                .expect("Failed to get current directory")
                .parent()
                .expect("Failed to get parent directory")
                .to_path_buf();
            let runtime_candidates = RuntimeCandidates::for_development(&project_root);
            let runtime = resolve_runtime(runtime_candidates)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, e)) })?;
            
            let python_runner = Arc::new(python_runner::PythonRunner::new(
                runtime.clone(),
                vec![
                    ("FINNHUB_KEY".into(), std::env::var("FINNHUB_KEY").unwrap_or_default()),
                    ("POLYGON_KEY".into(), std::env::var("POLYGON_KEY").unwrap_or_default()),
                    ("GNEWS_API_KEY".into(), std::env::var("GNEWS_API_KEY").unwrap_or_default()),
                ],
            ));
            let daemon = Arc::new(DaemonClient::new(runtime.clone()));
            let akshare_client = quotes::AkshareQuoteBatchClient::new(python_runner.clone());
            let quote_cache = Arc::new(quotes::QuoteCache::new(30));
            let daemon_quote_provider = Box::new(services::daemon_quote_provider::DaemonQuoteProvider::new(daemon.clone()));
            let quote_provider_router = Arc::new(quotes::AsyncQuoteProviderRouter::with_cache_and_fallback(
                vec![
                    Box::new(quotes::AkshareQuoteProvider::new(akshare_client)),
                    daemon_quote_provider,
                ],
                Arc::new(quotes::SystemClock),
                Arc::new(quotes::InMemoryProviderCooldown::default()),
                Some(quote_cache),
                None,
            ));
            let resource_migrations = app
                .path()
                .resource_dir()
                .ok()
                .map(|path| path.join("migrations"));
            let migrations_dir = storage::resolve_migrations_dir(
                resource_migrations,
                cfg!(debug_assertions),
            )
            .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            let storage = Arc::new(storage::StorageManager::new(
                    std::path::PathBuf::from("fincept.db"),
                    std::path::PathBuf::from("fincept_cache.db"),
                    migrations_dir,
                )
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?);

            // Initialize news RSS service with timer and TTL
            let news_policy = datahub::producer::TopicPolicy {
                ttl_ms: 600_000,  // 10 minutes
                ..Default::default()
            };
            datahub.set_policy("news:general", news_policy.clone());
            datahub.set_pattern_policy("news:*", news_policy);

            let python_source = Arc::new(NewsPythonSource::new(python_runner.clone()));
            let news_service = Arc::new(NewsRssService::new(datahub.clone()).with_storage(storage.clone()).with_python_source(python_source));
            let news_analyzer: Arc<dyn NewsAnalyzer> = Arc::new(PythonNewsAnalyzer::new(python_runner.clone()));
            let mut mcp_service = mcp::McpService::new();
            mcp_service.register_news_tools(news_service.clone(), storage.clone());
            mcp_service.register_news_analyzer_tool(news_analyzer.clone());
            let mcp_service = Arc::new(mcp_service);
            let ns = news_service.clone();
            tauri::async_runtime::spawn(async move {
                ns.refresh().await;
                tracing::info!("News RSS initial fetch complete");

                // Timer refresh every 10 minutes
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(600));
                interval.tick().await; // skip immediate tick
                loop {
                    interval.tick().await;
                    ns.refresh().await;
                    tracing::info!("News RSS timer refresh complete");
                }
            });

            // Initialize MarketDataService
            let market_service = Arc::new(MarketDataService::new(datahub.clone(), daemon.clone(), quote_provider_router.clone()));
            let hub = datahub.clone();
            let ms = market_service.clone();
            tauri::async_runtime::spawn(async move {
                ms.setup_policies().await;
                hub.register_producer("market_data", ms).await;
                tracing::info!("MarketDataService registered with DataHub");
            });

            app.manage(AppState {
                datahub: datahub.clone(),
                python_runner: python_runner.clone(),
                quote_provider_router,
                storage: storage.clone(),
                news_service: news_service.clone(),
                mcp_service: mcp_service.clone(),
                news_analyzer,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::greet,
            commands::market_commands::get_quotes,
            commands::market_commands::search_symbols,
            commands::market_commands::search_symbols_info,
            commands::market_commands::debug_data_pipeline,
            commands::auth_commands::login,
            commands::auth_commands::logout,
            commands::auth_commands::get_session,
            commands::trading_commands::get_positions,
            commands::trading_commands::place_order,
            commands::trading_commands::get_orderbook,
            commands::mcp_commands::mcp_call,
            commands::mcp_commands::mcp_call_with_args,
            commands::portfolio_commands::get_portfolios,
            commands::portfolio_commands::get_portfolio_summary,
            commands::news_commands::refresh_news,
            commands::news_commands::get_news,
            commands::news_commands::get_top_news,
            commands::news_commands::search_news,
            commands::news_commands::get_news_status,
            commands::news_commands::analyze_news_article,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Fincept Terminal");
}
