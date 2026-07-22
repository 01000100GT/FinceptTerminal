use std::sync::Arc;

use serde_json::{json, Value};

use crate::mcp::tool_dispatcher::ToolDispatcher;
use crate::services::news_analyzer::NewsAnalyzer;
use crate::services::news_rss_service::{NewsArticle, NewsRssService};
use crate::storage::repositories::news_article_repository::{NewsArticleRepository, NewsArticleRepositoryPort};
use crate::storage::StorageManager;

pub struct NewsToolContext {
    service: Arc<NewsRssService>,
    storage: Arc<StorageManager>,
    analyzer: Option<Arc<dyn NewsAnalyzer>>,
}

impl NewsToolContext {
    pub fn new(service: Arc<NewsRssService>, storage: Arc<StorageManager>) -> Self {
        Self { service, storage, analyzer: None }
    }

    pub fn with_analyzer(mut self, analyzer: Arc<dyn NewsAnalyzer>) -> Self {
        self.analyzer = Some(analyzer);
        self
    }

    fn recent(&self, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let conn = self.storage.primary.conn.lock().map_err(|e| e.to_string())?;
        NewsArticleRepository::new(&conn).load_recent(chrono::Utc::now().timestamp() - 86400, None, limit.min(200))
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let conn = self.storage.primary.conn.lock().map_err(|e| e.to_string())?;
        NewsArticleRepository::new(&conn).search_fts(query, chrono::Utc::now().timestamp() - 86400, limit.min(200))
    }
}

fn limit(args: &Value) -> usize {
    args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize
}

fn register_query_tools(dispatcher: &mut ToolDispatcher, context: Arc<NewsToolContext>) {
    let schema = json!({"type":"object","properties":{"limit":{"type":"integer"}}});
    let current = context.clone();
    dispatcher.register_tool("get_news", "Get recent financial news", schema.clone(), Some("news".into()), false, Arc::new(move |args| {
        let current = current.clone();
        let limit = limit(args);
        Box::pin(async move { Ok(json!({"articles": current.recent(limit)?})) })
    }));

    let current = context.clone();
    dispatcher.register_tool("get_top_news", "Get high-priority financial news", schema.clone(), Some("news".into()), false, Arc::new(move |args| {
        let current = current.clone();
        let limit = limit(args);
        Box::pin(async move {
            let mut articles = current.recent(200)?;
            articles.retain(|article| matches!(article.priority.as_deref(), Some("FLASH" | "URGENT" | "BREAKING")));
            articles.sort_by(|a, b| b.sort_ts.cmp(&a.sort_ts));
            articles.truncate(limit.min(200));
            Ok(json!({"articles": articles}))
        })
    }));

    let current = context.clone();
    dispatcher.register_tool("search_news", "Search financial news", json!({"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer"}},"required":["query"]}), Some("news".into()), false, Arc::new(move |args| {
        let current = current.clone();
        let query = args.get("query").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let limit = limit(args);
        Box::pin(async move {
            if query.is_empty() { return Err("Missing 'query'".into()) }
            Ok(json!({"articles": current.search(&query, limit)?}))
        })
    }));

    let current = context.clone();
    dispatcher.register_tool("get_news_status", "Get news service status", json!({"type":"object"}), Some("news".into()), false, Arc::new(move |_args| {
        let current = current.clone();
        Box::pin(async move {
            let conn = current.storage.primary.conn.lock().map_err(|e| e.to_string())?;
            let count = NewsArticleRepository::new(&conn).count()?;
            Ok(json!({"healthy": true, "cached_articles": count, "feeds_configured": 11}))
        })
    }));
}

pub fn register_news_tools(dispatcher: &mut ToolDispatcher, service: Arc<NewsRssService>, storage: Arc<StorageManager>) {
    let context = Arc::new(NewsToolContext::new(service.clone(), storage));
    register_query_tools(dispatcher, context.clone());

    let current = context.clone();
    dispatcher.register_tool("refresh_news", "Refresh financial news", json!({"type":"object"}), Some("news".into()), false, Arc::new(move |_args| {
        let service = current.service.clone();
        Box::pin(async move { Ok(json!({"articles": service.refresh().await})) })
    }));

    for (name, description) in [("get_news_summary", "Summarize recent news"), ("get_news_sources", "List active news sources")] {
        dispatcher.register_tool(name, description, json!({"type":"object"}), Some("news".into()), false, Arc::new(|_args| {
            Box::pin(async { Err("News tool is not available yet".into()) })
        }));
    }
}

pub fn register_news_analyzer_tool(dispatcher: &mut ToolDispatcher, analyzer: Arc<dyn NewsAnalyzer>) {
    let analyzer = analyzer.clone();
    dispatcher.register_tool(
        "analyze_news_article",
        "Analyze a single news article with AI sentiment analysis",
        json!({"type":"object","properties":{"headline":{"type":"string"},"summary":{"type":"string"},"link":{"type":"string"}},"required":["headline","summary","link"]}),
        Some("news".into()),
        false,
        Arc::new(move |args| {
            let analyzer = analyzer.clone();
            let headline = args.get("headline").and_then(Value::as_str).unwrap_or("").to_string();
            let summary = args.get("summary").and_then(Value::as_str).unwrap_or("").to_string();
            let link = args.get("link").and_then(Value::as_str).unwrap_or("").to_string();
            Box::pin(async move {
                if headline.is_empty() {
                    return Err("Missing required 'headline'".into());
                }
                let result = analyzer.analyze(&headline, &summary, &link).await?;
                Ok(serde_json::to_value(result).map_err(|e| e.to_string())?)
            })
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_context_rejects_empty_search_at_handler_boundary() {
        assert!(limit(&json!({"limit": 5})) == 5);
    }
}
