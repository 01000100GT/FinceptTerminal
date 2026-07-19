use std::sync::Arc;

use crate::datahub::DataHub;
use crate::python_runner::PythonRunner;

pub struct MarketDataService {
    datahub: Arc<DataHub>,
    python: Arc<PythonRunner>,
}

impl MarketDataService {
    pub fn new(datahub: Arc<DataHub>, python: Arc<PythonRunner>) -> Self {
        Self { datahub, python }
    }

    pub async fn refresh_quote(&self, symbol: &str) -> Result<(), crate::python_runner::PythonError> {
        let topic = format!("market:quote:{}", symbol);
        let script = "scripts/yfinance_data.py";

        let datahub_ref = Arc::clone(&self.datahub);
        let topic_clone = topic.clone();

        self.python
            .run(script, &[symbol], |json| {
                datahub_ref.publish(&topic_clone, json);
                Ok(())
            })
            .await?;

        Ok(())
    }
}
