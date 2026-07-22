use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// 单篇 AI 分析的统一返回结构。
/// Python 和 MCP LLM 两条路径均映射到此类型。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NewsAnalysis {
    pub summary: String,
    pub sentiment: SentimentAnalysis,
    pub market_impact: MarketImpactData,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub key_points: Vec<String>,
    pub risk_signals: RiskSignals,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SentimentAnalysis {
    /// -1.0 (极空) .. 1.0 (极多)
    pub score: f64,
    /// BULLISH / BEARISH / NEUTRAL
    #[serde(default)]
    pub label: String,
    /// 置信度 0.0 .. 1.0
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MarketImpactData {
    /// LOW / MEDIUM / HIGH / UNKNOWN
    #[serde(default)]
    pub urgency: String,
    /// 自然语言预测摘要
    #[serde(default)]
    pub prediction: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RiskSignals {
    #[serde(default)]
    pub regulatory: Option<RiskSignal>,
    #[serde(default)]
    pub geopolitical: Option<RiskSignal>,
    #[serde(default)]
    pub operational: Option<RiskSignal>,
    #[serde(default)]
    pub market: Option<RiskSignal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RiskSignal {
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub details: String,
}

/// 新闻分析器抽象 trait。
/// 输入包含 headline、summary、link 而非仅有 URL。
#[async_trait]
pub trait NewsAnalyzer: Send + Sync {
    async fn analyze(
        &self,
        headline: &str,
        summary: &str,
        link: &str,
    ) -> Result<NewsAnalysis, String>;
}

/// 空分析器 —— 用于未配置时的占位实现。
pub struct NoopAnalyzer;

#[async_trait]
impl NewsAnalyzer for NoopAnalyzer {
    async fn analyze(&self, _headline: &str, _summary: &str, _link: &str) -> Result<NewsAnalysis, String> {
        Ok(NewsAnalysis {
            summary: "Analysis not available (no analyzer configured).".into(),
            ..Default::default()
        })
    }
}

/// Python NLP 分析器 —— 调用 `news_nlp.py analyze_sentiment_batch`。
/// 包装单篇文章为批量输入并映射结果到 `NewsAnalysis`。
pub struct PythonNewsAnalyzer {
    runner: std::sync::Arc<crate::python_runner::PythonRunner>,
}

impl PythonNewsAnalyzer {
    pub fn new(runner: std::sync::Arc<crate::python_runner::PythonRunner>) -> Self {
        Self { runner }
    }
}

#[async_trait]
impl NewsAnalyzer for PythonNewsAnalyzer {
    async fn analyze(
        &self,
        headline: &str,
        summary: &str,
        link: &str,
    ) -> Result<NewsAnalysis, String> {
        let input = serde_json::json!([{
            "id": link,
            "headline": headline,
            "summary": summary,
        }]);
        let input_str = input.to_string();

        let output = self
            .runner
            .run_script("news_nlp.py", &["analyze_sentiment_batch", &input_str], |_| Ok(()))
            .await
            .map_err(|e| format!("Failed to run news_nlp.py: {}", e))?;

        let parsed: serde_json::Value =
            serde_json::from_str(&output).map_err(|e| format!("Invalid JSON from news_nlp.py: {}", e))?;

        map_python_result(&parsed, headline)
    }
}

/// 将 `news_nlp.py analyze_sentiment_batch` 的 JSON 输出映射到 `NewsAnalysis`。
fn map_python_result(parsed: &serde_json::Value, headline: &str) -> Result<NewsAnalysis, String> {
    let results = parsed
        .get("results")
        .and_then(|r| r.as_array());

    let first = results
        .and_then(|arr| arr.first())
        .ok_or_else(|| "No results from sentiment analysis".to_string())?;

    let score = first.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let label = first
        .get("sentiment")
        .and_then(|v| v.as_str())
        .unwrap_or("NEUTRAL")
        .to_uppercase();
    let confidence = first
        .get("confidence")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let sentiment = SentimentAnalysis {
        score,
        label,
        confidence,
    };

    let summary = format!(
        "AI analysis of \"{}\": sentiment is {} (score: {:.2}, confidence: {:.0}%).",
        headline,
        sentiment.label,
        sentiment.score,
        sentiment.confidence * 100.0
    );

    Ok(NewsAnalysis {
        summary,
        sentiment,
        market_impact: MarketImpactData::default(),
        keywords: Vec::new(),
        topics: Vec::new(),
        key_points: Vec::new(),
        risk_signals: RiskSignals::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_news_analysis_default() {
        let analysis = NewsAnalysis::default();
        assert!(analysis.summary.is_empty());
        assert_eq!(analysis.sentiment.score, 0.0);
        assert!(analysis.sentiment.label.is_empty());
    }

    #[test]
    fn test_map_python_result_valid() {
        let json = serde_json::json!({
            "success": true,
            "engine": "vader",
            "results": [{
                "id": "https://example.com/article",
                "sentiment": "BEARISH",
                "score": -0.65,
                "confidence": 0.82,
                "positive_signals": 1,
                "negative_signals": 3
            }]
        });
        let result = map_python_result(&json, "Test headline").unwrap();
        assert_eq!(result.sentiment.label, "BEARISH");
        assert!((result.sentiment.score - (-0.65)).abs() < 0.001);
        assert!((result.sentiment.confidence - 0.82).abs() < 0.001);
        assert!(result.summary.contains("Test headline"));
        assert!(result.summary.contains("BEARISH"));
    }

    #[test]
    fn test_map_python_result_missing_fields_uses_defaults() {
        let json = serde_json::json!({
            "results": [{
                "id": "x"
            }]
        });
        let result = map_python_result(&json, "Minimal").unwrap();
        assert_eq!(result.sentiment.label, "NEUTRAL");
        assert_eq!(result.sentiment.score, 0.0);
        assert_eq!(result.sentiment.confidence, 0.0);
        assert!(result.market_impact.urgency.is_empty());
    }

    #[test]
    fn test_map_python_result_empty_results_errors() {
        let json = serde_json::json!({"results": []});
        let err = map_python_result(&json, "x").unwrap_err();
        assert!(err.contains("No results"));
    }

    #[test]
    fn test_map_python_result_no_results_key_errors() {
        let json = serde_json::json!({"success": true});
        let err = map_python_result(&json, "x").unwrap_err();
        assert!(err.contains("No results"));
    }
}
