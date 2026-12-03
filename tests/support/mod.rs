//! Shared test doubles for the injectable hook dependencies.
//!
//! These let integration tests drive a full `Hook::process` (including the
//! encryption and backup hooks, which in production prompt for a password and
//! shell out to `rclone`) without a terminal or a real `rclone` binary.

use rcloud::{HookDependencies, PasswordProvider, RcloneRunner};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// One `transfer` call, with what the source held at that moment (a directory
/// source may be a temp dir the engine reuses or removes afterwards).
#[derive(Debug, Clone)]
pub struct Transfer {
    pub src: String,
    pub dst: String,
    pub metadata: Vec<(String, String)>,
    pub overwrite: bool,
    /// Files under a directory source, relative path -> bytes. Empty for a file.
    pub snapshot: BTreeMap<String, Vec<u8>>,
}

/// Records every rclone call and returns canned results.
#[derive(Default)]
pub struct MockRcloneRunner {
    /// Invocations as `(method, args...)`, in call order.
    pub calls: Mutex<Vec<Vec<String>>>,
    /// Lines returned by `list`.
    pub list_result: Vec<String>,
    /// Value returned by `copy_to`.
    pub copy_to_result: bool,
    /// Value returned by `metadata`.
    pub metadata_result: Option<std::collections::BTreeMap<String, String>>,
    /// Features returned by `features`.
    pub features_result: std::collections::BTreeSet<String>,
    /// Bytes returned by `read_file`.
    pub file_result: Option<Vec<u8>>,
    /// Files a `transfer` writes into a local destination directory, as a
    /// download would: relative path -> bytes. Nothing is written when empty.
    pub download_files: Vec<(String, Vec<u8>)>,
    /// `transfer` calls, in order.
    pub transfers: Mutex<Vec<Transfer>>,
    /// Any rclone call panics: for tests proving a code path never reaches it.
    pub forbidden: bool,
    /// The n-th `transfer` call (1-based) exits with an error.
    pub failing_transfer: Option<usize>,
    /// What `read_file` returns once set, replacing `file_result`: lets a test
    /// publish the marker one push left for the next.
    pub served_file: Mutex<Option<Vec<u8>>>,
    /// What `list` returns once set, replacing `list_result`.
    pub served_list: Mutex<Option<Vec<String>>>,
}

impl MockRcloneRunner {
    pub fn new() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            list_result: Vec::new(),
            copy_to_result: true,
            metadata_result: None,
            features_result: Default::default(),
            file_result: None,
            download_files: Vec::new(),
            transfers: Mutex::new(Vec::new()),
            forbidden: false,
            failing_transfer: None,
            served_file: Mutex::new(None),
            served_list: Mutex::new(None),
        }
    }

    /// From now on `read_file` returns `bytes`.
    pub fn serve_file(&self, bytes: Vec<u8>) {
        *self.served_file.lock().unwrap() = Some(bytes);
    }

    /// From now on `list` returns `lines`.
    pub fn serve_list(&self, lines: Vec<String>) {
        *self.served_list.lock().unwrap() = Some(lines);
    }

    /// A runner whose n-th `transfer` (1-based) fails.
    pub fn with_failing_transfer(mut self, n: usize) -> Self {
        self.failing_transfer = Some(n);
        self
    }

    /// A runner whose every call panics.
    pub fn forbidden() -> Self {
        Self {
            forbidden: true,
            ..Self::new()
        }
    }

    fn assert_allowed(&self, method: &str) {
        assert!(
            !self.forbidden,
            "rclone `{method}` called, but it is forbidden here"
        );
    }

    pub fn with_download(mut self, files: Vec<(&str, Vec<u8>)>) -> Self {
        self.download_files = files.into_iter().map(|(n, b)| (n.to_string(), b)).collect();
        self
    }

    /// Snapshot of the `transfer` calls.
    pub fn transfers(&self) -> Vec<Transfer> {
        self.transfers.lock().unwrap().clone()
    }

    pub fn with_list(mut self, lines: Vec<String>) -> Self {
        self.list_result = lines;
        self
    }

    pub fn with_copy_to(mut self, ok: bool) -> Self {
        self.copy_to_result = ok;
        self
    }

    fn record(&self, parts: &[&str]) {
        self.calls
            .lock()
            .unwrap()
            .push(parts.iter().map(|s| s.to_string()).collect());
    }

    /// Snapshot of recorded calls.
    pub fn recorded(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl RcloneRunner for MockRcloneRunner {
    fn transfer(
        &self,
        src: &str,
        dst: &str,
        metadata: &[(&str, &str)],
        overwrite: bool,
    ) -> anyhow::Result<std::process::ExitStatus> {
        self.assert_allowed("transfer");
        self.record(&["transfer", src, dst]);

        for (key, value) in metadata {
            self.record(&["transfer_metadata", key, value]);
        }

        let mut snapshot = BTreeMap::new();
        if Path::new(src).is_dir() {
            for entry in walkdir::WalkDir::new(src)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_file())
            {
                let relative = entry.path().strip_prefix(src).unwrap();
                snapshot.insert(
                    relative.to_string_lossy().into_owned(),
                    std::fs::read(entry.path())?,
                );
            }
        }

        self.transfers.lock().unwrap().push(Transfer {
            src: src.to_string(),
            dst: dst.to_string(),
            metadata: metadata
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            overwrite,
            snapshot,
        });

        if self.failing_transfer == Some(self.transfers.lock().unwrap().len()) {
            return Ok(failure_status());
        }

        if !self.download_files.is_empty() && Path::new(dst).is_dir() {
            for (name, bytes) in &self.download_files {
                let target = Path::new(dst).join(name);
                std::fs::create_dir_all(target.parent().unwrap())?;
                std::fs::write(target, bytes)?;
            }
        }

        Ok(success_status())
    }

    fn metadata(
        &self,
        remote_path: &str,
    ) -> anyhow::Result<Option<std::collections::BTreeMap<String, String>>> {
        self.assert_allowed("metadata");
        self.record(&["metadata", remote_path]);
        Ok(self.metadata_result.clone())
    }

    fn list_remotes(&self) -> anyhow::Result<Vec<(String, String)>> {
        self.assert_allowed("list_remotes");
        self.record(&["list_remotes"]);
        Ok(Vec::new())
    }

    fn features(&self, remote_name: &str) -> anyhow::Result<std::collections::BTreeSet<String>> {
        self.assert_allowed("features");
        self.record(&["features", remote_name]);
        Ok(self.features_result.clone())
    }

    fn copy_to(&self, src: &str, dst: &str) -> anyhow::Result<bool> {
        self.assert_allowed("copy_to");
        self.record(&["copy_to", src, dst]);
        Ok(self.copy_to_result)
    }

    fn list(&self, remote_path: &str) -> anyhow::Result<Vec<String>> {
        self.assert_allowed("list");
        self.record(&["list", remote_path]);
        Ok(self
            .served_list
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| self.list_result.clone()))
    }

    fn purge(&self, remote_path: &str) -> anyhow::Result<()> {
        self.assert_allowed("purge");
        self.record(&["purge", remote_path]);
        Ok(())
    }

    fn read_file(&self, remote_path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        self.assert_allowed("read_file");
        self.record(&["read_file", remote_path]);
        Ok(self
            .served_file
            .lock()
            .unwrap()
            .clone()
            .or_else(|| self.file_result.clone()))
    }

    fn delete_file(&self, remote_path: &str) -> anyhow::Result<()> {
        self.assert_allowed("delete_file");
        self.record(&["delete_file", remote_path]);
        Ok(())
    }
}

/// Returns a fixed password without prompting.
pub struct MockPasswordProvider {
    pub password: String,
}

impl MockPasswordProvider {
    pub fn new(password: impl Into<String>) -> Self {
        Self {
            password: password.into(),
        }
    }
}

impl PasswordProvider for MockPasswordProvider {
    fn get(&self) -> anyhow::Result<String> {
        Ok(self.password.clone())
    }
}

/// Builds a [`HookDependencies`] backed by the given mocks.
pub fn test_dependencies(
    rclone: Arc<dyn RcloneRunner>,
    password: Arc<dyn PasswordProvider>,
) -> HookDependencies {
    HookDependencies { rclone, password }
}

/// Convenience: dependencies with no-op mocks (empty password, always-ok rclone).
pub fn default_test_dependencies() -> HookDependencies {
    test_dependencies(
        Arc::new(MockRcloneRunner::new()),
        Arc::new(MockPasswordProvider::new("")),
    )
}

/// A successful `ExitStatus` portable across platforms.
fn failure_status() -> std::process::ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(1 << 8)
    }
    #[cfg(not(unix))]
    {
        std::process::Command::new("cmd")
            .args(["/C", "exit 1"])
            .status()
            .unwrap()
    }
}

fn success_status() -> std::process::ExitStatus {
    // Spawning `true`/cmd is the simplest portable way to obtain a real
    // successful ExitStatus without platform-specific from_raw.
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(0)
    }
    #[cfg(not(unix))]
    {
        std::process::Command::new("cmd")
            .args(["/C", "exit 0"])
            .status()
            .expect("failed to produce success status")
    }
}
