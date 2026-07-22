use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use serde_json::Value;

use crate::python_runner::PythonRunner;
use super::news_enrichment;
use super::news_rss_service::NewsArticle;

pub struct NewsPythonSource {
    runner: Arc<PythonRunner>,
}

impl NewsPythonSource {
    pub fn new(runner: Arc<PythonRunner>) -> Self {
        Self { runner }
    }

    pub async fn search_gnews(&self, query: &str, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let limit_arg = limit.min(50).to_string();
        let output = self.runner.run_script(
            "fetch_company_news.py",
            &["search", query, &limit_arg, "7d", "en", "US"],
            |_| Ok(()),
        ).await.map_err(|error| error.to_string())?;
        parse_gnews(&output, query)
    }

    pub async fn search_akshare(&self, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let endpoint = "news_economic_baidu";
        let output = self.runner.run_script(endpoint_script(), &[endpoint], |_| Ok(())).await.map_err(|error| error.to_string())?;
        parse_akshare(&output, endpoint, limit)
    }
}

fn endpoint_script() -> &'static str {
    "akshare_news.py"
}

fn parse_gnews(output: &str, _query: &str) -> Result<Vec<NewsArticle>, String> {
    let value: Value = serde_json::from_str(output).map_err(|error| error.to_string())?;
    if !value.get("success").and_then(Value::as_bool).unwrap_or(false) {
        return Err(value.get("error").and_then(Value::as_str).unwrap_or("GNews failed").to_string());
    }
    let items = value.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(items.iter().filter_map(|item| {
        let headline = item.get("title").and_then(Value::as_str)?.trim().to_string();
        if headline.is_empty() { return None; }
        let link = item.get("url").and_then(Value::as_str).unwrap_or("").to_string();
        let mut article = NewsArticle {
            id: stable_id(&headline, &link),
            headline,
            summary: item.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
            source: item.get("publisher").and_then(Value::as_str).unwrap_or("GNews").to_string(),
            link,
            category: "MARKETS".to_string(),
            region: "GLOBAL".to_string(),
            sort_ts: parse_timestamp(item.get("published_date").and_then(Value::as_str)),
            tier: 3,
            priority: None,
            sentiment: None,
            impact: None,
            threat_level: None,
            threat_cat: None,
            threat_conf: 0.0,
            tickers: None,
            lang: Some("en".to_string()),
            source_flag: 2,
        };
        news_enrichment::enrich_article(&mut article);
        Some(article)
    }).collect())
}

fn parse_akshare(output: &str, endpoint: &str, limit: usize) -> Result<Vec<NewsArticle>, String> {
    let value: Value = serde_json::from_str(output).map_err(|error| error.to_string())?;
    if !value.get("success").and_then(Value::as_bool).unwrap_or(false) {
        return Err(value.get("error").and_then(Value::as_str).unwrap_or("AkShare failed").to_string());
    }
    let Some(items) = value.get("data").and_then(Value::as_array) else { return Ok(Vec::new()) };
    Ok(items.iter().take(limit.min(50)).filter_map(|item| {
        let headline = first_text(item, &["标题", "title", "新闻标题", "名称"])?;
        if headline.is_empty() { return None; }
        let link = first_text(item, &["链接", "url", "link"]).unwrap_or_default();
        let mut article = NewsArticle {
            id: stable_id(&headline, &link),
            headline,
            summary: first_text(item, &["摘要", "summary", "内容", "新闻内容"]).unwrap_or_default(),
            source: first_text(item, &["来源", "source", "发布机构"]).unwrap_or_else(|| "AkShare".to_string()),
            link,
            category: if endpoint == "news_economic_baidu" { "ECONOMIC".to_string() } else { "MARKETS".to_string() },
            region: "CN".to_string(),
            sort_ts: parse_timestamp(first_text(item, &["日期", "时间", "发布时间", "date"]).as_deref()),
            tier: 2,
            priority: None,
            sentiment: None,
            impact: None,
            threat_level: None,
            threat_cat: None,
            threat_conf: 0.0,
            tickers: None,
            lang: Some("zh".to_string()),
            source_flag: 3,
        };
        news_enrichment::enrich_article(&mut article);
        article.lang = Some("zh".to_string());
        Some(article)
    }).collect())
}

fn first_text(item: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| item.get(*key).and_then(Value::as_str).map(str::trim).filter(|value| !value.is_empty()).map(ToOwned::to_owned))
}

fn stable_id(headline: &str, link: &str) -> String {
    let mut hasher = DefaultHasher::new();
    headline.to_lowercase().hash(&mut hasher);
    link.hash(&mut hasher);
    format!("python-{:x}", hasher.finish())
}

fn parse_timestamp(value: Option<&str>) -> i64 {
    value.and_then(|raw| chrono::DateTime::parse_from_rfc3339(raw).ok().map(|date| date.timestamp()))
        .or_else(|| value.and_then(|raw| chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S").ok().map(|date| date.and_utc().timestamp())))
        .unwrap_or_else(|| chrono::Utc::now().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_gnews_envelope() {
        let articles = parse_gnews(r#"{"success":true,"data":[{"title":"Apple rally","description":"Results","url":"https://example.test/a","publisher":"Test","published_date":"2025-06-02T07:00:00"}]}"#, "Apple").unwrap();
        assert_eq!(articles.len(), 1);
        assert_eq!(articles[0].source, "Test");
    }

    #[test]
    fn maps_akshare_chinese_fields() {
        let articles = parse_akshare(r#"{"success":true,"data":[{"标题":"央行发布政策","内容":"重要消息","日期":"2025-06-02 07:00:00"}]}"#, "news_economic_baidu", 20).unwrap();
        assert_eq!(articles[0].lang.as_deref(), Some("zh"));
        assert_eq!(articles[0].category, "ECONOMIC");
    }
}
