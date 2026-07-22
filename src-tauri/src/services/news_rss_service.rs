use std::sync::Arc;
use std::time::{Duration, Instant};
use std::collections::HashSet;

use quick_xml::events::Event;
use quick_xml::Reader;
use regex_lite::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tracing::{debug, info};

use crate::datahub::DataHub;
use crate::storage::repositories::news_article_repository::{NewsArticleRepository, NewsArticleRepositoryPort};
use crate::storage::StorageManager;
use super::news_enrichment;
use super::news_python_sources::NewsPythonSource;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NewsArticle {
    pub id: String,
    pub headline: String,
    pub summary: String,
    pub source: String,
    pub link: String,
    pub category: String,
    pub region: String,
    pub sort_ts: i64,
    pub tier: i32,
    // Enrichment fields
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentiment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threat_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threat_cat: Option<String>,
    #[serde(default)]
    pub threat_conf: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tickers: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default)]
    pub source_flag: i32,
}

struct FeedSource {
    id: &'static str,
    name: &'static str,
    url: &'static str,
    category: &'static str,
    region: &'static str,
    tier: i32,
}

const FEEDS: &[FeedSource] = &[
    FeedSource { id: "ap-top", name: "AP Top News", url: "https://rsshub.app/apnews/topics/ap-top-news", category: "GEOPOLITICS", region: "GLOBAL", tier: 1 },
    FeedSource { id: "bloomberg-mkts", name: "Bloomberg Markets", url: "https://feeds.bloomberg.com/markets/news.rss", category: "MARKETS", region: "GLOBAL", tier: 2 },
    FeedSource { id: "wsj-markets", name: "WSJ Markets", url: "https://feeds.a.dj.com/rss/RSSMarketsMain.xml", category: "MARKETS", region: "US", tier: 2 },
    FeedSource { id: "cnbc-finance", name: "CNBC Finance", url: "https://search.cnbc.com/rs/search/combinedcms/view.xml?partnerId=wrss01&id=100003114", category: "MARKETS", region: "US", tier: 2 },
    FeedSource { id: "marketwatch", name: "MarketWatch", url: "https://feeds.marketwatch.com/marketwatch/topstories/", category: "MARKETS", region: "US", tier: 2 },
    FeedSource { id: "bbc-business", name: "BBC Business", url: "http://feeds.bbci.co.uk/news/business/rss.xml", category: "MARKETS", region: "GLOBAL", tier: 2 },
    FeedSource { id: "reuters-mkts", name: "Investing.com", url: "https://www.investing.com/rss/news.rss", category: "MARKETS", region: "GLOBAL", tier: 2 },
    FeedSource { id: "economist", name: "The Economist", url: "https://www.economist.com/finance-and-economics/rss.xml", category: "ECONOMIC", region: "GLOBAL", tier: 2 },
    FeedSource { id: "techcrunch", name: "TechCrunch", url: "https://techcrunch.com/feed/", category: "TECH", region: "GLOBAL", tier: 2 },
    FeedSource { id: "coindesk", name: "CoinDesk", url: "https://www.coindesk.com/arc/outboundfeeds/rss/", category: "CRYPTO", region: "GLOBAL", tier: 2 },
    FeedSource { id: "bbc-world", name: "BBC World", url: "http://feeds.bbci.co.uk/news/world/rss.xml", category: "GEOPOLITICS", region: "GLOBAL", tier: 2 },
];

pub struct NewsRssService {
    datahub: Arc<DataHub>,
    storage: Option<Arc<StorageManager>>,
    python_source: Option<Arc<NewsPythonSource>>,
    client: Client,
    last_refresh: Mutex<Option<Instant>>,
}

impl NewsRssService {
    pub fn new(datahub: Arc<DataHub>) -> Self {
        let mut builder = Client::builder()
            .timeout(Duration::from_secs(4))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");

        if let Ok(proxy) = std::env::var("NEWS_HTTP_PROXY") {
            if !proxy.trim().is_empty() {
                if let Ok(configured_proxy) = reqwest::Proxy::all(proxy.trim()) {
                    builder = builder.proxy(configured_proxy);
                }
            }
        }

        Self {
            datahub,
            storage: None,
            python_source: None,
            client: builder.build().unwrap_or_else(|_| Client::new()),
            last_refresh: Mutex::new(None),
        }
    }

    pub fn with_storage(mut self, storage: Arc<StorageManager>) -> Self {
        self.storage = Some(storage);
        self
    }

    pub fn with_python_source(mut self, source: Arc<NewsPythonSource>) -> Self {
        self.python_source = Some(source);
        self
    }

    pub async fn search(&self, query: &str, cutoff: i64, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let mut articles = if let Some(storage) = &self.storage {
            let conn = storage.primary.conn.lock().map_err(|e| e.to_string())?;
            NewsArticleRepository::new(&conn).search_fts(query, cutoff, limit.min(200)).unwrap_or_default()
        } else {
            Vec::new()
        };
        if articles.len() < limit.min(20) {
            if let Some(source) = &self.python_source {
                let python_articles = if is_china_query(query) {
                    source.search_akshare(limit).await
                } else {
                    source.search_gnews(query, limit).await
                };
                if let Ok(mut fetched) = python_articles {
                    articles.append(&mut fetched);
                    let mut seen = HashSet::new();
                    articles.retain(|article| seen.insert(if article.link.is_empty() { article.headline.to_lowercase() } else { article.link.to_lowercase() }));
                    articles.sort_by(|left, right| right.sort_ts.cmp(&left.sort_ts));
                    articles.truncate(limit.min(200));
                    if let Some(storage) = &self.storage {
                        if let Ok(conn) = storage.primary.conn.lock() {
                            let mut repository = NewsArticleRepository::new(&conn);
                            let _ = repository.upsert_batch(&articles);
                        }
                    }
                }
            }
        }
        Ok(articles)
    }

    pub async fn refresh(&self) -> Vec<NewsArticle> {
        let mut articles = Vec::new();
        let mut handles = Vec::new();

        for feed in FEEDS {
            let client = self.client.clone();
            let url = feed.url.to_string();
            let id = feed.id.to_string();
            let source = feed.name.to_string();
            let category = feed.category.to_string();
            let region = feed.region.to_string();
            let tier = feed.tier;

            handles.push(tokio::spawn(async move {
                match client.get(&url).send().await {
                    Ok(resp) => {
                        match resp.text().await {
                            Ok(xml) => {
                                let parsed = parse_rss(&xml, &id, &source, &category, &region, tier);
                                (id, parsed)
                            }
                            Err(e) => {
                                debug!("News RSS {}: read error: {}", id, e);
                                (id, Vec::new())
                            }
                        }
                    }
                    Err(e) => {
                        debug!("News RSS {}: fetch error: {}", id, e);
                        (id, Vec::new())
                    }
                }
            }));
        }

        for handle in handles {
            if let Ok((_id, mut feed_articles)) = handle.await {
                articles.append(&mut feed_articles);
            }
        }

        let mut seen = HashSet::new();
        articles.retain(|article| {
            let key = if article.link.is_empty() {
                article.headline.to_lowercase()
            } else {
                article.link.to_lowercase()
            };
            seen.insert(key)
        });
        articles.sort_by(|a, b| b.sort_ts.cmp(&a.sort_ts));
        articles.truncate(200);

        if let Some(storage) = &self.storage {
            let now = chrono::Utc::now().timestamp();
            if let Ok(mut conn) = storage.primary.conn.lock() {
                let mut repository = NewsArticleRepository::new(&mut conn);
                if !articles.is_empty() {
                    if let Err(error) = repository.upsert_batch(&articles) {
                        debug!("News cache write failed: {}", error);
                    }
                } else {
                    articles = repository.load_recent(now - 3600, None, 200).unwrap_or_default();
                }
                let _ = repository.prune_older_than(now - 3600);
            }
        }

        info!("News RSS: {} articles from {} feeds", articles.len(), FEEDS.len());

        if !articles.is_empty() {
            let hub = self.datahub.clone();
            let json = serde_json::to_value(&articles).unwrap_or_default();
            hub.publish("news:general", json);

            let mut categories = std::collections::HashSet::new();
            let mut tickers = std::collections::HashSet::new();
            for article in &articles {
                categories.insert(article.category.clone());
                if let Some(article_tickers) = &article.tickers {
                    for ticker in article_tickers.split(',').take(50) {
                        tickers.insert(ticker.to_uppercase());
                    }
                }
            }

            for category in categories {
                let payload: Vec<_> = articles
                    .iter()
                    .filter(|article| article.category == category)
                    .cloned()
                    .collect();
                hub.publish(&format!("news:category:{category}"), serde_json::to_value(payload).unwrap_or_default());
            }

            for ticker in tickers.into_iter().take(50) {
                let payload: Vec<_> = articles
                    .iter()
                    .filter(|article| article.tickers.as_deref().unwrap_or("").split(',').any(|value| value == ticker))
                    .cloned()
                    .collect();
                hub.publish(&format!("news:symbol:{ticker}"), serde_json::to_value(payload).unwrap_or_default());
            }
        }

        let mut last = self.last_refresh.lock().await;
        last.replace(Instant::now());

        articles
    }
}

fn is_china_query(query: &str) -> bool {
    ["A股", "上证", "深证", "港股", "中国", "财经", "央行", "人民币"].iter().any(|keyword| query.contains(keyword))
}

fn parse_rss(xml: &str, feed_id: &str, source: &str, category: &str, region: &str, tier: i32) -> Vec<NewsArticle> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut articles = Vec::new();
    let mut buf = Vec::new();
    let mut in_item = false;
    let mut in_entry = false;
    let mut current_tag = String::new();
    let mut title = String::new();
    let mut desc = String::new();
    let mut link = String::new();
    let mut date_str = String::new();
    let mut idx = 0i64;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                current_tag = String::from_utf8_lossy(e.name().as_ref()).to_lowercase();
                match current_tag.as_str() {
                    "item" => { in_item = true; title.clear(); desc.clear(); link.clear(); date_str.clear(); }
                    "entry" => { in_entry = true; title.clear(); desc.clear(); link.clear(); date_str.clear(); }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                let text = e.unescape().unwrap_or_default().to_string();
                if in_item || in_entry {
                    match current_tag.as_str() {
                        "title" => title.push_str(&text),
                        "description" | "summary" => desc.push_str(&text),
                        "link" => link.push_str(&text),
                        "pubdate" | "published" | "updated" => date_str.push_str(&text),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_lowercase();
                if tag == "item" && in_item && !title.is_empty() {
                    idx += 1;
                    let now = chrono::Utc::now().timestamp();
                    let mut article = NewsArticle {
                        id: format!("{}-{}-{}", feed_id, now, idx),
                        headline: title.clone(),
                        summary: strip_html(&desc).chars().take(300).collect(),
                        source: source.to_string(),
                        link: link.clone(),
                        category: category.to_string(),
                        region: region.to_string(),
                        sort_ts: parse_date(&date_str).unwrap_or(now),
                        tier,
                        priority: None,
                        sentiment: None,
                        impact: None,
                        threat_level: None,
                        threat_cat: None,
                        threat_conf: 0.0,
                        tickers: None,
                        lang: None,
                        source_flag: 1,
                    };
                    normalize_article(&mut article);
                    news_enrichment::enrich_article(&mut article);
                    articles.push(article);
                    in_item = false;
                }
                if tag == "entry" && in_entry && !title.is_empty() {
                    idx += 1;
                    let now = chrono::Utc::now().timestamp();
                    let mut article = NewsArticle {
                        id: format!("{}-{}-{}", feed_id, now, idx),
                        headline: title.clone(),
                        summary: strip_html(&desc).chars().take(300).collect(),
                        source: source.to_string(),
                        link: link.clone(),
                        category: category.to_string(),
                        region: region.to_string(),
                        sort_ts: parse_date(&date_str).unwrap_or(now),
                        tier,
                        priority: None,
                        sentiment: None,
                        impact: None,
                        threat_level: None,
                        threat_cat: None,
                        threat_conf: 0.0,
                        tickers: None,
                        lang: None,
                        source_flag: 1,
                    };
                    normalize_article(&mut article);
                    news_enrichment::enrich_article(&mut article);
                    articles.push(article);
                    in_entry = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                debug!("XML parse error in {}: {:?}", feed_id, e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    articles
}

fn strip_html(html: &str) -> String {
    let re = Regex::new(r"<[^>]*>").unwrap();
    let stripped = re.replace_all(html, "");
    let mut result = String::with_capacity(stripped.len());
    let mut prev_space = true;
    for c in stripped.chars() {
        if c.is_whitespace() {
            if !prev_space {
                result.push(' ');
                prev_space = true;
            }
        } else {
            result.push(c);
            prev_space = false;
        }
    }
    result.trim().to_string()
}

fn normalize_article(article: &mut NewsArticle) {
    article.headline = strip_html(&article.headline);
    article.summary = strip_html(&article.summary);
    article.source = article.source.trim().to_string();
    article.link = article.link.trim().to_string();
    article.category = article.category.trim().to_uppercase();
    article.region = article.region.trim().to_uppercase();
    article.lang = None;
}

fn parse_date(s: &str) -> Option<i64> {
    // Try common RSS date formats
    for fmt in &["%a, %d %b %Y %H:%M:%S %z", "%Y-%m-%dT%H:%M:%S%z", "%Y-%m-%dT%H:%M:%SZ"] {
        if let Ok(dt) = chrono::DateTime::parse_from_str(s, fmt) {
            return Some(dt.timestamp());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_enriches_rss_article() {
        let xml = r#"<rss><channel><item><title>Breaking market crash $AAPL</title><description>Stocks plunge amid crisis</description><link>https://example.com/news</link><pubDate>Tue, 21 Jul 2026 10:00:00 +0000</pubDate></item></channel></rss>"#;
        let articles = parse_rss(xml, "test", "Test", "MARKETS", "GLOBAL", 1);

        assert_eq!(articles.len(), 1);
        assert_eq!(articles[0].priority.as_deref(), Some("URGENT"));
        assert_eq!(articles[0].sentiment.as_deref(), Some("NEGATIVE"));
        assert_eq!(articles[0].tickers.as_deref(), Some("AAPL"));
        assert_eq!(articles[0].lang.as_deref(), Some("en"));
    }

    #[test]
    fn strips_html_and_collapses_whitespace() {
        assert_eq!(strip_html("<p>One</p>\n  Two"), "One Two");
    }
}
