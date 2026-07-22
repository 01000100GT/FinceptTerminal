use tauri::State;

use crate::services::news_analyzer::NewsAnalysis;
use crate::services::news_rss_service::NewsArticle;
use crate::storage::repositories::news_article_repository::{NewsArticleRepository, NewsArticleRepositoryPort};
use crate::AppState;

fn cutoff_for(time_range: &str) -> Result<i64, String> {
    let seconds = match time_range.to_uppercase().as_str() {
        "1H" => 3600,
        "6H" => 21600,
        "24H" => 86400,
        "48H" => 172800,
        "7D" => 604800,
        "30D" => 2592000,
        value => return Err(format!("Unsupported time_range: {value}")),
    };
    Ok(chrono::Utc::now().timestamp() - seconds)
}

fn normalize_category(category: Option<String>) -> Result<Option<String>, String> {
    let Some(category) = category else { return Ok(None) };
    let uppercase = category.to_uppercase();
    let category = match uppercase.as_str() {
        "ALL" => return Ok(None),
        "MKT" => "MARKETS",
        "EARN" => "EARNINGS",
        "ECO" => "ECONOMIC",
        "CRPT" => "CRYPTO",
        "GEO" => "GEOPOLITICS",
        "NRG" => "ENERGY",
        "DEF" => "DEFENSE",
        value if ["MARKETS", "EARNINGS", "ECONOMIC", "CRYPTO", "GEOPOLITICS", "ENERGY", "DEFENSE", "TECH", "REGULATORY"].contains(&value) => value,
        value => return Err(format!("Unsupported category: {value}")),
    };
    Ok(Some(category.to_string()))
}

fn filter_articles(mut articles: Vec<NewsArticle>, sentiment: Option<&str>, query: Option<&str>, limit: usize) -> Vec<NewsArticle> {
    articles.retain(|article| {
        let sentiment_match = sentiment.map(|value| value == "ALL" || article.sentiment.as_deref() == Some(value)).unwrap_or(true);
        let query_match = query.map(|value| {
            let value = value.to_lowercase();
            format!("{} {} {} {}", article.headline, article.summary, article.source, article.tickers.as_deref().unwrap_or("")).to_lowercase().contains(&value)
        }).unwrap_or(true);
        sentiment_match && query_match
    });
    articles.truncate(limit.min(200));
    articles
}

#[tauri::command]
pub fn get_news(category: Option<String>, time_range: Option<String>, sentiment: Option<String>, query: Option<String>, limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<NewsArticle>, String> {
    let cutoff = cutoff_for(time_range.as_deref().unwrap_or("24H"))?;
    let category = normalize_category(category)?;
    let conn = state.storage.primary.conn.lock().map_err(|e| e.to_string())?;
    let repo = NewsArticleRepository::new(&*conn);
    let articles = repo.load_recent(cutoff, category.as_deref(), 200)?;
    Ok(filter_articles(articles, sentiment.as_deref(), query.as_deref(), limit.unwrap_or(50)))
}

#[tauri::command]
pub async fn search_news(query: String, time_range: Option<String>, limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<NewsArticle>, String> {
    if query.trim().is_empty() { return Err("Missing 'query'".to_string()) }
    let cutoff = cutoff_for(time_range.as_deref().unwrap_or("24H"))?;
    state.news_service.search(query.trim(), cutoff, limit.unwrap_or(50).min(200)).await
}

#[tauri::command]
pub fn get_top_news(limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<NewsArticle>, String> {
    let conn = state.storage.primary.conn.lock().map_err(|e| e.to_string())?;
    let repo = NewsArticleRepository::new(&*conn);
    let mut articles = repo.load_recent(chrono::Utc::now().timestamp() - 86400, None, 200)?;
    articles.retain(|article| matches!(article.priority.as_deref(), Some("FLASH" | "URGENT" | "BREAKING")));
    articles.sort_by(|left, right| {
        let priority = |article: &NewsArticle| match article.priority.as_deref() {
            Some("FLASH") => 0,
            Some("URGENT") => 1,
            Some("BREAKING") => 2,
            _ => 3,
        };
        priority(left)
            .cmp(&priority(right))
            .then_with(|| right.sort_ts.cmp(&left.sort_ts))
    });
    articles.truncate(limit.unwrap_or(20).min(200));
    Ok(articles)
}

#[tauri::command]
pub fn get_news_status(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let conn = state.storage.primary.conn.lock().map_err(|e| e.to_string())?;
    let repo = NewsArticleRepository::new(&*conn);
    Ok(serde_json::json!({ "healthy": true, "feeds_configured": 11, "active_sources": 11, "cached_articles": repo.count()? }))
}

#[tauri::command]
pub async fn refresh_news(state: State<'_, AppState>) -> Result<Vec<NewsArticle>, String> {
    Ok(state.news_service.refresh().await)
}

#[tauri::command]
pub async fn analyze_news_article(headline: String, summary: String, link: String, state: State<'_, AppState>) -> Result<NewsAnalysis, String> {
    state.news_analyzer.analyze(&headline, &summary, &link).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_category_codes() {
        assert_eq!(normalize_category(Some("CRPT".to_string())).unwrap().as_deref(), Some("CRYPTO"));
        assert!(normalize_category(Some("UNKNOWN".to_string())).is_err());
    }

    #[test]
    fn filters_by_sentiment_and_query() {
        let mut article = NewsArticle {
            id: "1".to_string(), headline: "Bitcoin rally".to_string(), summary: "".to_string(), source: "Test".to_string(), link: "".to_string(), category: "CRYPTO".to_string(), region: "GLOBAL".to_string(), sort_ts: 1, tier: 2,
            priority: None, sentiment: Some("BULLISH".to_string()), impact: None, threat_level: None, threat_cat: None, threat_conf: 0.0, tickers: Some("BTC".to_string()), lang: Some("en".to_string()), source_flag: 1,
        };
        let filtered = filter_articles(vec![article.clone()], Some("BULLISH"), Some("bitcoin"), 20);
        assert_eq!(filtered.len(), 1);
        article.sentiment = Some("BEARISH".to_string());
        assert!(filter_articles(vec![article], Some("BULLISH"), None, 20).is_empty());
    }
}
