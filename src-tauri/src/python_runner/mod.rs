pub mod daemon;

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use thiserror::Error;
use tokio::process::Command;
use tokio::sync::Semaphore;
use tracing::{debug, error, info};

#[derive(Error, Debug)]
pub enum PythonError {
    #[error("Python process failed (exit code: {exit_code}): {stderr}")]
    Execution { exit_code: i32, stderr: String },
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct PythonRunner {
    pool: Arc<Semaphore>,
    venv_numpy1: PathBuf,
    venv_numpy2: PathBuf,
    api_keys: Vec<(String, String)>,
}

impl PythonRunner {
    pub fn new(venv_numpy1: PathBuf, venv_numpy2: PathBuf, api_keys: Vec<(String, String)>) -> Self {
        Self {
            pool: Arc::new(Semaphore::new(3)),
            venv_numpy1,
            venv_numpy2,
            api_keys,
        }
    }

    pub async fn run<S, F>(&self, script: S, args: &[&str], on_line: F) -> Result<String, PythonError>
    where
        S: AsRef<str>,
        F: Fn(Value) -> Result<(), ()>,
    {
        let _permit = self.pool.acquire().await.expect("semaphore closed");
        let venv = self.select_venv(script.as_ref());
        let python = venv.join("bin/python");

        debug!("Running Python script: {} with venv: {:?}", script.as_ref(), venv);

        let mut cmd = Command::new(&python);
        cmd.arg(script.as_ref())
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        for (key, value) in &self.api_keys {
            cmd.env(key, value);
        }

        let output = cmd.output().await?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();

        if !output.status.success() {
            error!(
                "Python script failed (exit: {}): {}",
                output.status.code().unwrap_or(-1),
                stderr
            );
            return Err(PythonError::Execution {
                exit_code: output.status.code().unwrap_or(-1),
                stderr,
            });
        }

        for line in stdout.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                if let Ok(json) = serde_json::from_str::<Value>(trimmed) {
                    let _ = on_line(json);
                }
            }
        }

        info!("Python script completed: {}", script.as_ref());
        Ok(stdout)
    }

    fn select_venv(&self, script: &str) -> &PathBuf {
        if script.contains("legacy_") {
            &self.venv_numpy1
        } else {
            &self.venv_numpy2
        }
    }
}
