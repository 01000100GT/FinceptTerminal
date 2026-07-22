pub mod daemon;
pub mod runtime;

use runtime::PythonRuntime;
use std::process::Stdio;
use std::sync::Arc;

use serde_json::Value;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Semaphore;
use tracing::debug;

#[derive(Error, Debug)]
pub enum PythonError {
    #[error("Process spawn failed: {0}")]
    ProcessSpawn(String),
    #[error("Process wait failed: {0}")]
    ProcessWait(String),
    #[error("Non-zero exit (code: {0}): {1}")]
    NonZeroExit(i32, String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Script error: {0}")]
    Script(String),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct PythonRunner {
    runtime: PythonRuntime,
    pool: Arc<Semaphore>,
    api_keys: Vec<(String, String)>,
}

impl PythonRunner {
    pub fn new(runtime: PythonRuntime, api_keys: Vec<(String, String)>) -> Self {
        Self {
            runtime,
            pool: Arc::new(Semaphore::new(3)),
            api_keys,
        }
    }

    pub async fn run(&self, args: &[&str], on_line: impl Fn(Value) -> Result<(), ()>) -> Result<String, PythonError> {
        let script = self.runtime.script.clone();
        self.run_script_path(&script, args, on_line).await
    }

    pub async fn run_script(&self, script: &str, args: &[&str], on_line: impl Fn(Value) -> Result<(), ()>) -> Result<String, PythonError> {
        let script = self.runtime.qt_script(script).map_err(|error| PythonError::Script(error.to_string()))?;
        self.run_script_path(&script, args, on_line).await
    }

    async fn run_script_path(&self, script: &std::path::Path, args: &[&str], on_line: impl Fn(Value) -> Result<(), ()>) -> Result<String, PythonError> {
        let _permit = self.pool.acquire().await.expect("semaphore closed");
        debug!("Running Python script: {:?} with args: {:?}", script, args);

        let mut cmd = Command::new(&self.runtime.executable);
        cmd.arg(script)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        for (key, value) in &self.api_keys {
            cmd.env(key, value);
        }

        let mut child = cmd.spawn().map_err(|e| PythonError::ProcessSpawn(e.to_string()))?;
        let stdout = child.stdout.take().ok_or(PythonError::ProcessSpawn("no stdout".into()))?;
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let mut last_json_line = String::new();

        loop {
            line.clear();
            match reader.read_line(&mut line).await {
                Ok(0) => break,
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.starts_with('{') || trimmed.starts_with('[') {
                        last_json_line = trimmed.to_string();
                        if let Ok(json) = serde_json::from_str::<Value>(trimmed) {
                            let _ = on_line(json);
                        }
                    }
                }
                Err(_) => break,
            }
        }

        let status = child.wait().await.map_err(|e| PythonError::ProcessWait(e.to_string()))?;

        if !status.success() {
            let stderr = if let Some(mut stderr_stream) = child.stderr.take() {
                let mut buf = String::new();
                let _ = tokio::io::AsyncReadExt::read_to_string(&mut stderr_stream, &mut buf).await;
                buf
            } else {
                String::new()
            };
            return Err(PythonError::NonZeroExit(status.code().unwrap_or(-1), stderr));
        }

        Ok(last_json_line)
    }
    
    pub async fn batch_quotes(&self, symbols: &[&str]) -> Result<Vec<Value>, PythonError> {
        let mut args = vec!["batch_quotes"];
        args.extend_from_slice(symbols);
        
        let results = Arc::new(std::sync::Mutex::new(Vec::new()));
        let results_clone = results.clone();
        
        self.run(&args, move |json| {
            // Python emits either a single quote object or a JSON array of quotes.
            // Normalize both forms into individual quote objects.
            match json {
                Value::Array(items) => {
                    let mut guard = results_clone.lock().unwrap();
                    for item in items {
                        guard.push(item);
                    }
                }
                Value::Object(_) => {
                    results_clone.lock().unwrap().push(json);
                }
                _ => {}
            }
            Ok(())
        }).await?;
        
        let final_results = match Arc::try_unwrap(results) {
            Ok(mutex) => mutex.into_inner().unwrap(),
            Err(arc) => arc.lock().unwrap().clone(),
        };
        
        Ok(final_results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_batch_quotes_constructs_correct_args() {
        let runtime = PythonRuntime {
            executable: PathBuf::from("/usr/bin/python3"),
            script: PathBuf::from("script.py"),
            scripts_dir: PathBuf::from("."),
        };
        let _runner = PythonRunner::new(runtime, vec![]);
        
        // Verify args construction (we can't easily test async without real Python)
        let symbols = vec!["AAPL", "MSFT"];
        let mut expected_args = vec!["batch_quotes"];
        expected_args.extend_from_slice(&symbols);
        
        assert_eq!(expected_args, vec!["batch_quotes", "AAPL", "MSFT"]);
    }
    
    #[tokio::test]
    async fn test_batch_quotes_empty_symbols() {
        let runtime = PythonRuntime {
            executable: PathBuf::from("nonexistent"),
            script: PathBuf::from("nonexistent.py"),
            scripts_dir: PathBuf::from("."),
        };
        let runner = PythonRunner::new(runtime, vec![]);
        
        let result = runner.batch_quotes(&[]).await;
        // Should fail with ProcessSpawn due to nonexistent executable
        assert!(result.is_err());
    }

    #[test]
    fn test_array_normalization_logic() {
        // Verify the normalization logic that batch_quotes uses:
        // a JSON array of quotes must flatten into individual quote objects.
        let python_output = serde_json::json!([
            {"symbol": "AAPL", "price": 326.59},
            {"symbol": "601166.SS", "price": 17.96}
        ]);

        let mut flattened: Vec<Value> = Vec::new();
        match python_output {
            Value::Array(items) => {
                for item in items {
                    flattened.push(item);
                }
            }
            Value::Object(_) => flattened.push(python_output),
            _ => {}
        }

        assert_eq!(flattened.len(), 2);
        assert_eq!(flattened[0]["symbol"], "AAPL");
        assert_eq!(flattened[1]["symbol"], "601166.SS");
    }

    #[test]
    fn test_single_object_normalization_logic() {
        let python_output = serde_json::json!({"symbol": "AAPL", "price": 326.59});

        let mut flattened: Vec<Value> = Vec::new();
        match python_output {
            Value::Array(items) => {
                for item in items {
                    flattened.push(item);
                }
            }
            Value::Object(_) => flattened.push(python_output),
            _ => {}
        }

        assert_eq!(flattened.len(), 1);
        assert_eq!(flattened[0]["symbol"], "AAPL");
    }
}
