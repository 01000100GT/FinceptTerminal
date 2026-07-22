use rusqlite::{params, Connection, Result as SqlResult};

use crate::services::news_rss_service::NewsArticle;

pub trait NewsArticleRepositoryPort {
    fn upsert_batch(&mut self, articles: &[NewsArticle]) -> Result<(), String>;
    fn load_recent(&self, since_ts: i64, category: Option<&str>, limit: usize) -> Result<Vec<NewsArticle>, String>;
    fn search_fts(&self, query: &str, since_ts: i64, limit: usize) -> Result<Vec<NewsArticle>, String>;
    fn count(&self) -> Result<i64, String>;
    fn prune_older_than(&mut self, cutoff_ts: i64) -> Result<usize, String>;
}

pub struct NewsArticleRepository<'a> {
    conn: &'a Connection,
}

impl<'a> NewsArticleRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    fn select_sql(filter: &str) -> String {
        format!(
            "SELECT id, headline, COALESCE(summary, ''), COALESCE(source, ''), COALESCE(link, ''), COALESCE(category, ''), COALESCE(region, ''), COALESCE(sort_ts, 0), COALESCE(tier, 4), priority, sentiment, impact, threat_level, threat_cat, COALESCE(threat_conf, 0), tickers, lang, COALESCE(source_flag, 0) FROM news_articles {} ORDER BY sort_ts DESC LIMIT ?{}",
            filter,
            if filter.contains("category =") { 3 } else { 2 }
        )
    }

    fn map_article(row: &rusqlite::Row<'_>) -> SqlResult<NewsArticle> {
        Ok(NewsArticle {
            id: row.get(0)?,
            headline: row.get(1)?,
            summary: row.get(2)?,
            source: row.get(3)?,
            link: row.get(4)?,
            category: row.get(5)?,
            region: row.get(6)?,
            sort_ts: row.get(7)?,
            tier: row.get(8)?,
            priority: row.get(9)?,
            sentiment: row.get(10)?,
            impact: row.get(11)?,
            threat_level: row.get(12)?,
            threat_cat: row.get(13)?,
            threat_conf: row.get(14)?,
            tickers: row.get(15)?,
            lang: row.get(16)?,
            source_flag: row.get(17)?,
        })
    }
}

impl NewsArticleRepositoryPort for NewsArticleRepository<'_> {
    fn upsert_batch(&mut self, articles: &[NewsArticle]) -> Result<(), String> {
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for article in articles {
            tx.execute(
                "INSERT INTO news_articles (id, headline, summary, source, region, category, link, sort_ts, priority, sentiment, impact, tickers, tier, lang, threat_level, threat_cat, threat_conf, source_flag) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18) ON CONFLICT(id) DO UPDATE SET headline=excluded.headline, summary=excluded.summary, source=excluded.source, region=excluded.region, category=excluded.category, link=excluded.link, sort_ts=excluded.sort_ts, priority=excluded.priority, sentiment=excluded.sentiment, impact=excluded.impact, tickers=excluded.tickers, tier=excluded.tier, lang=excluded.lang, threat_level=excluded.threat_level, threat_cat=excluded.threat_cat, threat_conf=excluded.threat_conf, source_flag=excluded.source_flag",
                params![article.id, article.headline, article.summary, article.source, article.region, article.category, article.link, article.sort_ts, article.priority, article.sentiment, article.impact, article.tickers, article.tier, article.lang, article.threat_level, article.threat_cat, article.threat_conf, article.source_flag],
            ).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    fn load_recent(&self, since_ts: i64, category: Option<&str>, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let mut stmt = if category.is_some() {
            self.conn.prepare(&Self::select_sql("WHERE sort_ts >= ?1 AND category = ?2")).map_err(|e| e.to_string())?
        } else {
            self.conn.prepare(&Self::select_sql("WHERE sort_ts >= ?1")).map_err(|e| e.to_string())?
        };
        let rows = if let Some(category) = category {
            stmt.query_map(params![since_ts, category, limit as i64], Self::map_article)
        } else {
            stmt.query_map(params![since_ts, limit as i64], Self::map_article)
        }.map_err(|e| e.to_string())?;
        rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
    }

    fn search_fts(&self, query: &str, since_ts: i64, limit: usize) -> Result<Vec<NewsArticle>, String> {
        let sql = format!("SELECT a.id, a.headline, COALESCE(a.summary, ''), COALESCE(a.source, ''), COALESCE(a.link, ''), COALESCE(a.category, ''), COALESCE(a.region, ''), COALESCE(a.sort_ts, 0), COALESCE(a.tier, 4), a.priority, a.sentiment, a.impact, a.threat_level, a.threat_cat, COALESCE(a.threat_conf, 0), a.tickers, a.lang, COALESCE(a.source_flag, 0) FROM news_articles a JOIN news_fts f ON f.id = a.id WHERE a.sort_ts >= ?1 AND news_fts MATCH ?2 ORDER BY a.sort_ts DESC LIMIT ?3");
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![since_ts, query, limit as i64], Self::map_article).map_err(|e| e.to_string())?;
        rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
    }

    fn count(&self) -> Result<i64, String> {
        self.conn.query_row("SELECT COUNT(*) FROM news_articles", [], |row| row.get(0)).map_err(|e| e.to_string())
    }

    fn prune_older_than(&mut self, cutoff_ts: i64) -> Result<usize, String> {
        self.conn.execute("DELETE FROM news_articles WHERE sort_ts < ?1", params![cutoff_ts]).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn article(id: &str, sort_ts: i64) -> NewsArticle {
        NewsArticle {
            id: id.to_string(),
            headline: format!("Headline {id}"),
            summary: "Summary".to_string(),
            source: "Test".to_string(),
            link: format!("https://example.com/{id}"),
            category: "MARKETS".to_string(),
            region: "GLOBAL".to_string(),
            sort_ts,
            tier: 2,
            priority: Some("NORMAL".to_string()),
            sentiment: Some("NEUTRAL".to_string()),
            impact: Some("LOW".to_string()),
            threat_level: None,
            threat_cat: None,
            threat_conf: 0.0,
            tickers: None,
            lang: Some("en".to_string()),
            source_flag: 1,
        }
    }

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../../../migrations/v013_news_articles.sql")).unwrap();
        conn
    }

    #[test]
    fn upsert_load_search_and_prune() {
        let mut conn = setup();
        let mut repo = NewsArticleRepository::new(&conn);
        repo.upsert_batch(&[article("one", 200), article("two", 100)]).unwrap();
        assert_eq!(repo.count().unwrap(), 2);
        assert_eq!(repo.load_recent(150, None, 10).unwrap().len(), 1);
        assert_eq!(repo.search_fts("Headline", 0, 10).unwrap().len(), 2);
        assert_eq!(repo.prune_older_than(150).unwrap(), 1);
        assert_eq!(repo.count().unwrap(), 1);
    }
}
