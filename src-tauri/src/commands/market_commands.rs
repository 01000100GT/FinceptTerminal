use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::datahub::DataHub;
use crate::python_runner::PythonRunner;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuoteData {
    pub symbol: String,
    pub price: f64,
    pub change: f64,
    pub change_percent: f64,
    pub volume: u64,
    pub high: f64,
    pub low: f64,
    pub open: f64,
}

#[tauri::command]
pub async fn get_quotes(
    symbols: Vec<String>,
    datahub: State<'_, Arc<DataHub>>,
    python: State<'_, Arc<PythonRunner>>,
) -> Result<Vec<QuoteData>, String> {
    let script = "fincept-qt/scripts/yfinance_data.py";
    let args: Vec<&str> = symbols.iter().map(|s| s.as_str()).collect();

    let hub = datahub.inner().clone();

    python
        .run(script, &args, |json| {
            if let Ok(quote) = serde_json::from_value::<QuoteData>(json.clone()) {
                let topic = format!("market:quote:{}", quote.symbol);
                hub.publish(&topic, json);
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?;

    Ok(Vec::new())
}

#[tauri::command]
pub async fn search_symbols(query: String) -> Result<Vec<String>, String> {
    let q = query.to_uppercase();
    let candidates: Vec<String> = match q.as_str() {
        "AAPL" | "A" => vec!["AAPL".into(), "AMZN".into(), "AMD".into(), "ADBE".into()],
        "TSLA" | "T" => vec!["TSLA".into(), "TSM".into()],
        "GOOG" | "G" => vec!["GOOGL".into(), "GOOG".into(), "GS".into()],
        "MSFT" | "M" => vec!["MSFT".into(), "META".into()],
        "NVDA" | "N" => vec!["NVDA".into(), "NFLX".into()],
        _ => symbols_starting_with(&q),
    };

    Ok(candidates)
}

fn symbols_starting_with(prefix: &str) -> Vec<String> {
    let all = vec![
        "AAPL", "AMZN", "AMD", "ADBE", "TSLA", "TSM", "GOOGL", "GOOG", "GS",
        "MSFT", "META", "NVDA", "NFLX", "SPY", "QQQ", "IWM",
    ];
    all.into_iter()
        .filter(|s| s.starts_with(prefix))
        .map(String::from)
        .collect()
}
