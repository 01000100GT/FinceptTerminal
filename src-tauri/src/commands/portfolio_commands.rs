use crate::storage::repositories::portfolio_repository::{PortfolioRepository, PortfolioSummary};

#[tauri::command]
pub fn get_portfolios(state: tauri::State<'_, crate::AppState>) -> Result<Vec<PortfolioSummary>, String> {
    let conn = state.storage.primary.conn.lock().map_err(|e| e.to_string())?;
    let repo = PortfolioRepository::new(&*conn);

    let portfolios = repo.list_portfolios()?;
    let mut summaries: Vec<PortfolioSummary> = Vec::new();

    for p in &portfolios {
        if let Ok(summary) = repo.get_summary(&p.id) {
            summaries.push(summary);
        }
    }

    Ok(summaries)
}

#[tauri::command]
pub fn get_portfolio_summary(portfolio_id: String, state: tauri::State<'_, crate::AppState>) -> Result<PortfolioSummary, String> {
    let conn = state.storage.primary.conn.lock().map_err(|e| e.to_string())?;
    let repo = PortfolioRepository::new(&*conn);
    repo.get_summary(&portfolio_id)
}
