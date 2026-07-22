use std::path::{Path, PathBuf};
use thiserror::Error;

/// Resolved, absolute paths for the Python quote runtime.
/// Both fields are verified to exist before this value is constructed.
#[derive(Debug, Clone)]
pub struct PythonRuntime {
    /// Absolute path to the Python executable.
    pub executable: PathBuf,
    /// Absolute path to yfinance_data.py.
    pub script: PathBuf,
    pub scripts_dir: PathBuf,
}

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("Python executable not found; checked candidates: {0}")]
    ExecutableNotFound(String),
    #[error("Quote script not found; checked candidates: {0}")]
    ScriptNotFound(String),
    #[error("Invalid Qt script name: {0}")]
    InvalidScriptName(String),
}

/// Candidates provided to the resolver for development and packaged execution.
pub struct RuntimeCandidates {
    /// Python executable candidates in priority order.
    pub executables: Vec<PathBuf>,
    /// Quote script candidates in priority order.
    pub scripts: Vec<PathBuf>,
}

impl RuntimeCandidates {
    /// Build the standard development candidate list from a repository root anchor.
    /// System Python is included as a fallback.
    pub fn for_development(repo_root: &Path) -> Self {
        let executables = vec![
            repo_root.join("venv-numpy2/bin/python3"),
            repo_root.join("venv-numpy2/bin/python"),
            PathBuf::from("/usr/local/bin/python3"),
            PathBuf::from("/usr/bin/python3"),
        ];
        let scripts = vec![
            repo_root.join("fincept-qt/scripts/yfinance_data.py"),
        ];
        Self { executables, scripts }
    }

    /// Build the packaged macOS candidate list from Tauri resource and executable directories.
    pub fn for_packaged(resource_dir: &Path, exe_dir: &Path) -> Self {
        let executables = vec![
            resource_dir.join("venv-numpy2/bin/python3"),
            resource_dir.join("venv-numpy2/bin/python"),
            exe_dir.join("venv-numpy2/bin/python3"),
        ];
        let scripts = vec![
            resource_dir.join("scripts/yfinance_data.py"),
            exe_dir.join("scripts/yfinance_data.py"),
        ];
        Self { executables, scripts }
    }
}

impl PythonRuntime {
    pub fn qt_script(&self, name: &str) -> Result<PathBuf, RuntimeError> {
        let path = Path::new(name);
        if name.is_empty() || path.is_absolute() || path.components().any(|component| matches!(component, std::path::Component::ParentDir)) {
            return Err(RuntimeError::InvalidScriptName(name.to_string()));
        }
        let script = self.scripts_dir.join(path);
        if script.is_file() {
            Ok(script)
        } else {
            Err(RuntimeError::ScriptNotFound(script.display().to_string()))
        }
    }
}

/// Select the first existing candidate from each list and return a resolved runtime.
pub fn resolve_runtime(candidates: RuntimeCandidates) -> Result<PythonRuntime, RuntimeError> {
    let executable = candidates
        .executables
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .ok_or_else(|| {
            let checked = candidates
                .executables
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            RuntimeError::ExecutableNotFound(checked)
        })?;

    let script = candidates
        .scripts
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .ok_or_else(|| {
            let checked = candidates
                .scripts
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            RuntimeError::ScriptNotFound(checked)
        })?;

    let scripts_dir = script.parent().unwrap_or(Path::new(".")).to_path_buf();
    Ok(PythonRuntime { executable, script, scripts_dir })
}

/// Resolve the development runtime anchored at `CARGO_MANIFEST_DIR`.
pub fn resolve_development_runtime() -> Result<PythonRuntime, RuntimeError> {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    resolve_runtime(RuntimeCandidates::for_development(&repo_root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "fincept_runtime_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn make_file(dir: &Path, relative: &str) -> PathBuf {
        let p = dir.join(relative);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"#!/usr/bin/env python3\n").unwrap();
        p
    }

    #[test]
    fn resolves_first_existing_executable_and_script() {
        let root = temp_dir();
        make_file(&root, "venv-numpy2/bin/python3");
        make_file(&root, "fincept-qt/scripts/yfinance_data.py");

        let runtime =
            resolve_runtime(RuntimeCandidates::for_development(&root)).unwrap();

        assert_eq!(runtime.executable, root.join("venv-numpy2/bin/python3"));
        assert_eq!(
            runtime.script,
            root.join("fincept-qt/scripts/yfinance_data.py")
        );
        assert_eq!(runtime.qt_script("yfinance_data.py").unwrap(), runtime.script);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn skips_missing_first_executable_and_uses_fallback() {
        let root = temp_dir();
        // Only python (not python3) exists
        make_file(&root, "venv-numpy2/bin/python");
        make_file(&root, "fincept-qt/scripts/yfinance_data.py");

        let runtime =
            resolve_runtime(RuntimeCandidates::for_development(&root)).unwrap();

        assert_eq!(runtime.executable, root.join("venv-numpy2/bin/python"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn returns_actionable_error_when_executable_missing() {
        let root = temp_dir();
        make_file(&root, "fincept-qt/scripts/yfinance_data.py");

        // Use custom candidates to avoid system Python fallback
        let candidates = RuntimeCandidates {
            executables: vec![
                root.join("venv-numpy2/bin/python3"),
                root.join("venv-numpy2/bin/python"),
            ],
            scripts: vec![root.join("fincept-qt/scripts/yfinance_data.py")],
        };
        let err = resolve_runtime(candidates).unwrap_err();

        let msg = err.to_string();
        assert!(msg.contains("Python executable not found"));
        assert!(msg.contains("python3") || msg.contains("python"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn returns_actionable_error_when_script_missing() {
        let root = temp_dir();
        make_file(&root, "venv-numpy2/bin/python3");

        let err = resolve_runtime(RuntimeCandidates::for_development(&root)).unwrap_err();

        let msg = err.to_string();
        assert!(msg.contains("Quote script not found"));
        assert!(msg.contains("yfinance_data.py"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn packaged_resolver_uses_resource_dir() {
        let root = temp_dir();
        let resource = root.join("resource");
        let exe_dir = root.join("exe");
        make_file(&resource, "venv-numpy2/bin/python3");
        make_file(&resource, "scripts/yfinance_data.py");
        fs::create_dir_all(&exe_dir).unwrap();

        let runtime =
            resolve_runtime(RuntimeCandidates::for_packaged(&resource, &exe_dir)).unwrap();

        assert_eq!(runtime.executable, resource.join("venv-numpy2/bin/python3"));
        assert_eq!(runtime.script, resource.join("scripts/yfinance_data.py"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_packaged_runtime_returns_error_with_candidates() {
        let root = temp_dir();
        let resource = root.join("resource");
        let exe_dir = root.join("exe");
        fs::create_dir_all(&resource).unwrap();
        fs::create_dir_all(&exe_dir).unwrap();

        let err =
            resolve_runtime(RuntimeCandidates::for_packaged(&resource, &exe_dir)).unwrap_err();

        assert!(err.to_string().contains("not found"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_or_missing_qt_script() {
        let root = temp_dir();
        let script = make_file(&root, "scripts/yfinance_data.py");
        let runtime = PythonRuntime { executable: root.join("python"), script: script.clone(), scripts_dir: root.join("scripts") };
        assert!(runtime.qt_script("../outside.py").is_err());
        assert!(runtime.qt_script("missing.py").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
