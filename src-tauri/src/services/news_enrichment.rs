use super::news_rss_service::NewsArticle;

pub fn enrich_article(article: &mut NewsArticle) {
    let text = format!("{} {}", article.headline, article.summary);
    let text_lower = text.to_lowercase();

    article.priority = Some(detect_priority(&text_lower));

    article.sentiment = Some(detect_sentiment(&text_lower));

    article.impact = Some(detect_impact(&text_lower, &article.category));

    let (threat_level, threat_cat, threat_conf) = detect_threat(&text_lower);
    article.threat_level = threat_level;
    article.threat_cat = threat_cat;
    article.threat_conf = threat_conf;

    article.tickers = extract_tickers(&text);

    article.lang = Some(detect_language(&text));
}

fn detect_priority(text: &str) -> String {
    const URGENT_KEYWORDS: &[&str] = &[
        "breaking", "urgent", "alert", "emergency", "crisis", "crash", "collapse",
        "突发", "紧急", "重大", "危机", "崩盘"
    ];
    const HIGH_KEYWORDS: &[&str] = &[
        "federal reserve", "fed", "interest rate", "inflation", "gdp", "unemployment",
        "央行", "利率", "通胀", "失业率", "gdp"
    ];

    if URGENT_KEYWORDS.iter().any(|kw| text.contains(kw)) {
        "URGENT".to_string()
    } else if HIGH_KEYWORDS.iter().any(|kw| text.contains(kw)) {
        "HIGH".to_string()
    } else {
        "NORMAL".to_string()
    }
}

fn detect_sentiment(text: &str) -> String {
    const POSITIVE_KEYWORDS: &[&str] = &[
        "surge", "gain", "rally", "soar", "record high", "breakthrough", "success",
        "上涨", "大涨", "突破", "创新高", "利好"
    ];
    const NEGATIVE_KEYWORDS: &[&str] = &[
        "fall", "drop", "plunge", "crash", "decline", "loss", "fail", "crisis",
        "下跌", "暴跌", "危机", "损失", "利空"
    ];

    let positive_count = POSITIVE_KEYWORDS.iter().filter(|kw| text.contains(*kw)).count();
    let negative_count = NEGATIVE_KEYWORDS.iter().filter(|kw| text.contains(*kw)).count();

    if positive_count > negative_count && positive_count > 0 {
        "POSITIVE".to_string()
    } else if negative_count > positive_count && negative_count > 0 {
        "NEGATIVE".to_string()
    } else {
        "NEUTRAL".to_string()
    }
}

fn detect_impact(text: &str, category: &str) -> String {
    const HIGH_IMPACT_KEYWORDS: &[&str] = &[
        "federal reserve", "fed decision", "interest rate", "gdp", "policy change",
        "央行决策", "政策", "利率", "gdp"
    ];
    const MEDIUM_IMPACT_KEYWORDS: &[&str] = &[
        "earnings", "merger", "acquisition", "ceo", "regulation",
        "财报", "并购", "监管"
    ];

    if category == "GEOPOLITICS" || HIGH_IMPACT_KEYWORDS.iter().any(|kw| text.contains(kw)) {
        "HIGH".to_string()
    } else if MEDIUM_IMPACT_KEYWORDS.iter().any(|kw| text.contains(kw)) {
        "MEDIUM".to_string()
    } else {
        "LOW".to_string()
    }
}

fn detect_threat(text: &str) -> (Option<String>, Option<String>, f64) {
    const GEOPOLITICAL_THREATS: &[&str] = &[
        "war", "conflict", "sanction", "tension", "military", "invasion",
        "战争", "冲突", "制裁", "军事"
    ];
    const ECONOMIC_THREATS: &[&str] = &[
        "recession", "depression", "crisis", "default", "bankruptcy",
        "衰退", "危机", "违约", "破产"
    ];
    const CYBER_THREATS: &[&str] = &[
        "cyber attack", "hack", "breach", "ransomware",
        "网络攻击", "黑客", "数据泄露"
    ];

    let geo_count = GEOPOLITICAL_THREATS.iter().filter(|kw| text.contains(*kw)).count();
    let econ_count = ECONOMIC_THREATS.iter().filter(|kw| text.contains(*kw)).count();
    let cyber_count = CYBER_THREATS.iter().filter(|kw| text.contains(*kw)).count();

    let max_count = geo_count.max(econ_count).max(cyber_count);

    if max_count == 0 {
        return (None, None, 0.0);
    }

    let conf = (max_count as f64 * 0.3).min(0.9);
    
    let (level, cat) = if max_count >= 3 {
        ("HIGH", if geo_count == max_count {
            "GEOPOLITICAL"
        } else if econ_count == max_count {
            "ECONOMIC"
        } else {
            "CYBER"
        })
    } else if max_count >= 2 {
        ("MEDIUM", if geo_count == max_count {
            "GEOPOLITICAL"
        } else if econ_count == max_count {
            "ECONOMIC"
        } else {
            "CYBER"
        })
    } else {
        ("LOW", if geo_count == max_count {
            "GEOPOLITICAL"
        } else if econ_count == max_count {
            "ECONOMIC"
        } else {
            "CYBER"
        })
    };

    (Some(level.to_string()), Some(cat.to_string()), conf)
}

fn extract_tickers(text: &str) -> Option<String> {
    use regex_lite::Regex;
    
    let re = Regex::new(r"\$([A-Z]{1,5})\b").ok()?;
    let tickers: Vec<String> = re
        .captures_iter(text)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string()))
        .collect();

    if tickers.is_empty() {
        None
    } else {
        Some(tickers.join(","))
    }
}

fn detect_language(text: &str) -> String {
    let chinese_chars = text.chars().filter(|c| {
        matches!(*c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF)
    }).count();
    
    if chinese_chars > 5 {
        "zh".to_string()
    } else {
        "en".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_priority_detection() {
        assert_eq!(detect_priority("breaking news market crash"), "URGENT");
        assert_eq!(detect_priority("fed raises interest rate"), "HIGH");
        assert_eq!(detect_priority("company reports earnings"), "NORMAL");
    }

    #[test]
    fn test_sentiment_detection() {
        assert_eq!(detect_sentiment("stocks surge to record high"), "POSITIVE");
        assert_eq!(detect_sentiment("market crash causes major losses"), "NEGATIVE");
        assert_eq!(detect_sentiment("company announces new product"), "NEUTRAL");
    }

    #[test]
    fn test_ticker_extraction() {
        let text = "Analysis of $AAPL and $TSLA performance";
        assert_eq!(extract_tickers(text), Some("AAPL,TSLA".to_string()));
    }

    #[test]
    fn test_language_detection() {
        assert_eq!(detect_language("This is English text"), "en");
        assert_eq!(detect_language("这是中文测试文本内容"), "zh");
    }
}
