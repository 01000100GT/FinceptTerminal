use std::sync::Arc;
use std::time::{Duration, Instant};

use quick_xml::events::Event;
use quick_xml::Reader;
use regex_lite::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tracing::{debug, info};

use crate::datahub::DataHub;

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
    client: Client,
    last_refresh: Mutex<Option<Instant>>,
}

impl NewsRssService {
    pub fn new(datahub: Arc<DataHub>) -> Self {
        Self {
            datahub,
            client: Client::builder()
                .timeout(Duration::from_secs(4))
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
                .build()
                .unwrap(),
            last_refresh: Mutex::new(None),
        }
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

        articles.sort_by(|a, b| b.sort_ts.cmp(&a.sort_ts));
        articles.truncate(200);

        info!("News RSS: {} articles from {} feeds", articles.len(), FEEDS.len());

        if !articles.is_empty() {
            let hub = self.datahub.clone();
            let json = serde_json::to_value(&articles).unwrap_or_default();
            hub.publish("news:general", json);
        }

        let mut last = self.last_refresh.lock().await;
        last.replace(Instant::now());

        articles
    }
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
                    articles.push(NewsArticle {
                        id: format!("{}-{}-{}", feed_id, now, idx),
                        headline: title.clone(),
                        summary: strip_html(&desc).chars().take(300).collect(),
                        source: source.to_string(),
                        link: link.clone(),
                        category: category.to_string(),
                        region: region.to_string(),
                        sort_ts: parse_date(&date_str).unwrap_or(now),
                        tier,
                    });
                    in_item = false;
                }
                if tag == "entry" && in_entry && !title.is_empty() {
                    idx += 1;
                    let now = chrono::Utc::now().timestamp();
                    articles.push(NewsArticle {
                        id: format!("{}-{}-{}", feed_id, now, idx),
                        headline: title.clone(),
                        summary: strip_html(&desc).chars().take(300).collect(),
                        source: source.to_string(),
                        link: link.clone(),
                        category: category.to_string(),
                        region: region.to_string(),
                        sort_ts: parse_date(&date_str).unwrap_or(now),
                        tier,
                    });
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

fn parse_date(s: &str) -> Option<i64> {
    // Try common RSS date formats
    for fmt in &["%a, %d %b %Y %H:%M:%S %z", "%Y-%m-%dT%H:%M:%S%z", "%Y-%m-%dT%H:%M:%SZ"] {
        if let Ok(dt) = chrono::DateTime::parse_from_str(s, fmt) {
            return Some(dt.timestamp());
        }
    }
    None
}
