use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{Mutex, Semaphore};
use tokio::time::timeout;
use tracing::{info, warn};

use super::runtime::PythonRuntime;
use crate::services::market_snapshot::MarketSnapshot;

#[derive(Error, Debug)]
pub enum DaemonError {
    #[error("Daemon process failed to start: {0}")]
    Spawn(String),
    #[error("Daemon ready timeout after {0}s")]
    ReadyTimeout(u64),
    #[error("Max retries ({0}) exceeded")]
    MaxRetries(u32),
    #[error("Request timeout")]
    RequestTimeout,
    #[error("Daemon exited unexpectedly")]
    UnexpectedExit,
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct DaemonClient {
    runtime: PythonRuntime,
    pool: Arc<Semaphore>,
    inner: Mutex<Option<DaemonInner>>,
    max_retries: u32,
}

struct DaemonInner {
    process: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
    read_buf: Vec<u8>,
    line_buf: Vec<u8>,
}

impl DaemonClient {
    pub fn new(runtime: PythonRuntime) -> Self {
        Self {
            runtime,
            pool: Arc::new(Semaphore::new(3)),
            inner: Mutex::new(None),
            max_retries: 5,
        }
    }

    pub async fn ensure_running(&self) -> Result<(), DaemonError> {
        let mut guard = self.inner.lock().await;
        if guard.is_some() {
            return Ok(());
        }
        *guard = Some(self.spawn_daemon().await?);
        Ok(())
    }

    async fn spawn_daemon(&self) -> Result<DaemonInner, DaemonError> {
        let mut child = Command::new(&self.runtime.executable)
            .arg(&self.runtime.script)
            .arg("--daemon")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| DaemonError::Spawn(e.to_string()))?;

        let stdin = child.stdin.take().ok_or(DaemonError::Spawn("no stdin".into()))?;
        let stdout = child.stdout.take().ok_or(DaemonError::Spawn("no stdout".into()))?;

        let timeout_dur = Duration::from_secs(15);
        let mut stdout_clone = stdout;
        let ready_result = timeout(timeout_dur, async {
            let mut buf = Vec::new();
            let mut temp = [0u8; 1];
            loop {
                match stdout_clone.read(&mut temp[..1]).await {
                    Ok(0) => return Err(DaemonError::UnexpectedExit),
                    Ok(_) => {
                        if temp[0] == b'\n' {
                            let line = String::from_utf8_lossy(&buf);
                            if let Ok(msg) = serde_json::from_str::<Value>(&line) {
                                if msg.get("ready").and_then(|v| v.as_bool()).unwrap_or(false) {
                                    info!("yfinance daemon ready (pid: {:?})", msg.get("pid"));
                                    return Ok(());
                                }
                            }
                            buf.clear();
                        } else {
                            buf.push(temp[0]);
                        }
                    }
                    Err(_e) => return Err(DaemonError::UnexpectedExit),
                }
            }
        })
        .await;

        match ready_result {
            Ok(Ok(())) => Ok(DaemonInner {
                process: child,
                stdin,
                stdout: stdout_clone,
                read_buf: Vec::with_capacity(65536),
                line_buf: Vec::with_capacity(1024),
            }),
            Ok(Err(e)) => {
                let _ = child.kill().await;
                Err(e)
            }
            Err(_elapsed) => {
                let _ = child.kill().await;
                Err(DaemonError::ReadyTimeout(15))
            }
        }
    }

    async fn write_frame(stdin: &mut ChildStdin, data: &[u8]) -> Result<(), DaemonError> {
        let len = data.len() as u32;
        let hdr = len.to_be_bytes();
        stdin.write_all(&hdr).await?;
        stdin.write_all(data).await?;
        stdin.flush().await?;
        Ok(())
    }

    async fn read_frame(stdout: &mut ChildStdout, buf: &mut Vec<u8>) -> Result<Value, DaemonError> {
        let mut hdr = [0u8; 4];
        stdout.read_exact(&mut hdr).await?;
        let len = u32::from_be_bytes(hdr) as usize;
        buf.resize(len, 0);
        stdout.read_exact(buf).await?;
        let value: Value = serde_json::from_slice(buf)?;
        Ok(value)
    }

    pub async fn send_and_recv(&self, payload: Value) -> Result<Value, DaemonError> {
        let _permit = self.pool.acquire().await.map_err(|_| DaemonError::RequestTimeout)?;
        let data = serde_json::to_vec(&payload)?;

        for attempt in 1..=self.max_retries {
            let mut guard = self.inner.lock().await;

            if guard.is_none() {
                *guard = Some(self.spawn_daemon().await?);
            }

            let inner = guard.as_mut().unwrap();

            // Send frame
            let send_result = Self::write_frame(&mut inner.stdin, &data).await;
            if let Err(e) = send_result {
                warn!("Daemon send failed (attempt {}/{}): {}", attempt, self.max_retries, e);
                let _ = inner.process.kill().await;
                *guard = None;
                drop(guard);
                if attempt == self.max_retries {
                    return Err(DaemonError::MaxRetries(self.max_retries));
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }

            // Read frame with timeout
            let recv_result = timeout(Duration::from_secs(30), Self::read_frame(&mut inner.stdout, &mut inner.read_buf)).await;

            match recv_result {
                Ok(Ok(response)) => {
                    return Ok(response);
                }
                Ok(Err(e)) => {
                    warn!("Daemon recv error (attempt {}/{}): {}", attempt, self.max_retries, e);
                    let _ = inner.process.kill().await;
                    *guard = None;
                    drop(guard);
                    if attempt == self.max_retries {
                        return Err(e);
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
                Err(_elapsed) => {
                    warn!("Daemon request timeout (attempt {}/{})", attempt, self.max_retries);
                    let _ = inner.process.kill().await;
                    *guard = None;
                    drop(guard);
                    if attempt == self.max_retries {
                        return Err(DaemonError::RequestTimeout);
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
            }
        }

        Err(DaemonError::MaxRetries(self.max_retries))
    }

    pub async fn batch_quotes(&self, symbols: &[&str]) -> Result<Value, DaemonError> {
        let payload = serde_json::json!({
            "action": "batch_quotes",
            "payload": {
                "symbols": symbols
            }
        });
        self.send_and_recv(payload).await
    }

    pub async fn batch_sparklines(&self, symbols: &[&str]) -> Result<Value, DaemonError> {
        let payload = serde_json::json!({
            "action": "batch_sparklines",
            "payload": {
                "symbols": symbols
            }
        });
        self.send_and_recv(payload).await
    }

    pub async fn historical_period(
        &self,
        symbol: &str,
        period: &str,
        interval: &str,
    ) -> Result<Value, DaemonError> {
        let payload = serde_json::json!({
            "action": "historical_period",
            "payload": {
                "symbol": symbol,
                "period": period,
                "interval": interval
            }
        });
        self.send_and_recv(payload).await
    }

    pub async fn batch_all(&self, symbols: &[&str]) -> Result<MarketSnapshot, DaemonError> {
        let payload = serde_json::json!({
            "action": "batch_all",
            "payload": {
                "symbols": symbols
            }
        });
        let response = self.send_and_recv(payload).await?;
        // Daemon wraps in {"ok": true, "result": <data>}
        let data = response.get("result").unwrap_or(&response);
        serde_json::from_value(data.clone()).map_err(DaemonError::Json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_encoding() {
        let payload = serde_json::json!({"action": "batch_quotes", "payload": {"symbols": ["AAPL"]}});
        let bytes = serde_json::to_vec(&payload).unwrap();
        assert!(!bytes.is_empty());
        let decoded: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded["action"], "batch_quotes");
        assert_eq!(decoded["payload"]["symbols"][0], "AAPL");
    }

    /// Resolve paths relative to project root (CARGO_MANIFEST_DIR/..)
    fn repo_root() -> std::path::PathBuf {
        let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        manifest.parent().unwrap().to_path_buf()
    }

    #[tokio::test]
    #[ignore = "requires DAEMON_TEST=1 and yfinance_data.py with --daemon support"]
    async fn test_daemon_batch_quotes() {
        if std::env::var("DAEMON_TEST").unwrap_or_default() != "1" {
            eprintln!("Skipping daemon integration test (set DAEMON_TEST=1 to run)");
            return;
        }

        let root = repo_root();
        let runtime = PythonRuntime {
            executable: root.join("venv-numpy2/bin/python3"),
            script: root.join("fincept-qt/scripts/yfinance_data.py"),
            scripts_dir: root.join("fincept-qt/scripts"),
        };
        let daemon = DaemonClient::new(runtime);

        daemon.ensure_running().await.expect("Daemon should start");
        let result = daemon.batch_quotes(&["AAPL", "MSFT"]).await.expect("batch_quotes should succeed");

        let quotes = result.get("quotes").and_then(|q| q.as_array());
        assert!(quotes.is_some(), "Response should contain 'quotes' array");

        if let Some(quotes) = quotes {
            assert!(!quotes.is_empty(), "Should have at least one quote");
            if let Some(first) = quotes.first() {
                assert!(first.get("symbol").is_some(), "Each quote should have 'symbol'");
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires DAEMON_TEST=1 and yfinance_data.py with --daemon support"]
    async fn test_daemon_batch_all() {
        if std::env::var("DAEMON_TEST").unwrap_or_default() != "1" {
            eprintln!("Skipping daemon integration test (set DAEMON_TEST=1 to run)");
            return;
        }

        let root = repo_root();
        let runtime = PythonRuntime {
            executable: root.join("venv-numpy2/bin/python3"),
            script: root.join("fincept-qt/scripts/yfinance_data.py"),
            scripts_dir: root.join("fincept-qt/scripts"),
        };
        let daemon = DaemonClient::new(runtime);

        daemon.ensure_running().await.expect("Daemon should start");
        let snapshot = daemon.batch_all(&["AAPL"]).await.expect("batch_all should succeed");

        assert!(!snapshot.quotes.is_empty(), "Should have at least one quote");
        assert!(!snapshot.histories.is_empty(), "Should have history entries");
        // sparklines may be empty depending on data availability
        let first_quote = &snapshot.quotes[0];
        assert!(first_quote.get("symbol").is_some(), "Quote should have 'symbol'");
        let price = first_quote.get("price").and_then(|v| v.as_f64()).unwrap_or(0.0);
        assert!(price > 0.0, "Quote price should be positive");
    }
}
