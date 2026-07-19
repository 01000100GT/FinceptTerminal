use std::sync::Arc;

use tauri::State;

use crate::datahub::DataHub;
use crate::services::news_rss_service::NewsRssService;

#[tauri::command]
pub async fn refresh_news(datahub: State<'_, Arc<DataHub>>) -> Result<Vec<crate::services::news_rss_service::NewsArticle>, String> {
    let service = NewsRssService::new(datahub.inner().clone());
    let articles = service.refresh().await;
    Ok(articles)
}
