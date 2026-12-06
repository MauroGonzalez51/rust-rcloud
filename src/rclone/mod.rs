//! The production [`RcloneRunner`]: spawns the real `rclone` binary, or with
//! the `embedded` feature runs rclone in-process.

// With `embedded` the binary never builds the process runner, which the library
// still offers for the default build.
#![cfg_attr(feature = "embedded", allow(dead_code))]

#[cfg(feature = "embedded")]
mod embedded;
pub mod progress;

#[cfg(feature = "embedded")]
pub use embedded::{LibRcloneRunner, run_cli};

use crate::ports::{RcloneRunner, TransferObserver, TransferOutcome};
use anyhow::Context;
use progress::{Line, parse_line};
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead;
use std::sync::{Arc, OnceLock};

/// Transfer flags every [`RcloneRunner::transfer`] call has, whatever the progress.
const COMMON_FLAGS: &[&str] = &["--checksum", "--transfers=8", "--checkers=16"];

/// `rclone`'s own display, drawn by `rclone` on the inherited terminal.
const OWN_PROGRESS_FLAGS: &[&str] = &["--progress"];

/// Progress as JSON lines on stderr, one a second, for rcloud to draw.
const JSON_PROGRESS_FLAGS: &[&str] = &[
    "--use-json-log",
    "--stats",
    "1s",
    "--stats-log-level",
    "NOTICE",
];

/// The runner this build uses: rclone in-process with the `embedded` feature,
/// otherwise the `rclone` binary at `path`. `observer`, when given, draws the
/// bar of transfers.
#[must_use]
pub fn runner(path: &str, observer: Option<Arc<dyn TransferObserver>>) -> Arc<dyn RcloneRunner> {
    #[cfg(feature = "embedded")]
    {
        let _ = path;
        let runner = LibRcloneRunner::new();
        Arc::new(match observer {
            Some(observer) => runner.with_observer(observer),
            None => runner,
        })
    }
    #[cfg(not(feature = "embedded"))]
    {
        let runner = ProcessRcloneRunner::new(path);
        Arc::new(match observer {
            Some(observer) => runner.with_observer(observer),
            None => runner,
        })
    }
}

/// Runs `rclone` by spawning the real binary at `path`.
#[derive(Clone)]
pub struct ProcessRcloneRunner {
    path: String,
    observer: Option<Arc<dyn TransferObserver>>,
    /// Whether this rclone reports progress in a form rcloud can read, found out
    /// by trying once and kept for the rest of the run.
    reports_progress: Arc<OnceLock<bool>>,
}

impl ProcessRcloneRunner {
    /// Creates a runner that spawns the `rclone` binary at `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            observer: None,
            reports_progress: Arc::new(OnceLock::new()),
        }
    }

    /// Lets transfers show a bar of their own through `observer`, when rclone's
    /// progress can be read; otherwise they keep rclone's own display.
    pub fn with_observer(mut self, observer: Arc<dyn TransferObserver>) -> Self {
        self.observer = Some(observer);
        self
    }

    /// Whether this rclone gives readable progress: copies a tiny file between two
    /// temporary directories and looks for a stats line with numeric bytes done
    /// and total. Cheap, local, and decided once per run.
    fn reports_progress(&self) -> bool {
        *self.reports_progress.get_or_init(|| {
            let readable = || -> anyhow::Result<bool> {
                let dir = tempfile::tempdir()?;
                let (src, dst) = (dir.path().join("src"), dir.path().join("dst"));
                std::fs::create_dir(&src)?;
                std::fs::write(src.join("probe"), [0u8; 4096])?;

                let output = std::process::Command::new(&self.path)
                    .arg("copy")
                    .arg(&src)
                    .arg(&dst)
                    .args(JSON_PROGRESS_FLAGS)
                    .output()?;

                Ok(output.status.success()
                    && String::from_utf8_lossy(&output.stderr)
                        .lines()
                        .any(|line| matches!(parse_line(line), Line::Stats(_))))
            };

            let readable = readable().unwrap_or(false);

            crate::log_debug!("rclone reports readable progress: {readable}");

            readable
        })
    }

    /// Runs `args` with rclone's progress as JSON on a piped stderr, drawing it
    /// through `observer`. A thread drains stderr for the whole life of the
    /// process, so rclone can never stall on a full pipe. Messages rclone logs
    /// are shown once the bar is gone, so they do not tear it.
    fn transfer_with_bar(
        &self,
        args: &[String],
        observer: &dyn TransferObserver,
    ) -> anyhow::Result<TransferOutcome> {
        let mut child = std::process::Command::new(&self.path)
            .args(args)
            .stderr(std::process::Stdio::piped())
            .spawn()
            .context("failed to spawn rclone process")?;

        let stderr = child.stderr.take().context("rclone has no stderr")?;
        let mut bar = observer.begin();

        let reader = std::thread::spawn(move || {
            let mut shown = Vec::new();

            for line in std::io::BufReader::new(stderr)
                .lines()
                .map_while(Result::ok)
            {
                match parse_line(&line) {
                    Line::Stats(stats) => bar.update(&stats),
                    Line::Log { level, msg } => shown.push((level, msg)),
                    Line::Other => shown.push(("raw".to_string(), line)),
                }
            }

            shown
        });

        let status = child.wait().context("failed to wait for rclone")?;
        let shown = reader.join().unwrap_or_default();

        for (level, msg) in shown {
            match level.as_str() {
                "error" | "critical" | "alert" | "emergency" => crate::log_error!("rclone: {msg}"),
                "raw" => eprintln!("{msg}"),
                _ => crate::log_warn!("rclone: {msg}"),
            }
        }

        Ok(TransferOutcome::new(status.success()))
    }
}

impl RcloneRunner for ProcessRcloneRunner {
    fn transfer(
        &self,
        src: &str,
        dst: &str,
        metadata: &[(&str, &str)],
        overwrite: bool,
    ) -> anyhow::Result<TransferOutcome> {
        // `copyto` preserves the destination name for a single file; `copy`
        // mirrors a directory's contents.
        let verb = match std::path::Path::new(src).is_file() {
            true => "copyto",
            false => "copy",
        };

        // The bar needs a terminal to draw on and a rclone that reports readable
        // progress; anything else keeps rclone's own display.
        let observer = self
            .observer
            .as_ref()
            .filter(|observer| observer.wants_bar())
            .filter(|_| self.reports_progress());

        let progress_flags = match observer {
            Some(_) => JSON_PROGRESS_FLAGS,
            None => OWN_PROGRESS_FLAGS,
        };

        let mut args = vec![verb.to_string(), src.to_string(), dst.to_string()];
        args.extend(progress_flags.iter().map(|f| f.to_string()));
        args.extend(COMMON_FLAGS.iter().map(|f| f.to_string()));

        if overwrite {
            args.push("--ignore-times".to_string());
        }

        if !metadata.is_empty() {
            args.push("--metadata".to_string());

            for (key, value) in metadata {
                args.push("--metadata-set".to_string());
                args.push(format!("{}={}", key, value));
            }
        }

        crate::log_trace!("{} {}", self.path, args.join(" "));

        if let Some(observer) = observer {
            return self.transfer_with_bar(&args, observer.as_ref());
        }

        let status = std::process::Command::new(&self.path)
            .args(&args)
            .status()
            .context("failed to spawn rclone process")?;

        Ok(TransferOutcome::new(status.success()))
    }

    fn metadata(&self, remote_path: &str) -> anyhow::Result<Option<BTreeMap<String, String>>> {
        crate::log_trace!("{} lsjson --metadata {}", self.path, remote_path);

        let output = std::process::Command::new(&self.path)
            .args(["lsjson", "--metadata", remote_path])
            .output()
            .context("failed to execute rclone lsjson")?;

        if !output.status.success() {
            return Ok(None);
        }

        let entries: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout)
            .context("failed to parse rclone lsjson output")?;

        Ok(entries
            .first()
            .and_then(|entry| entry.get("Metadata"))
            .and_then(|meta| meta.as_object())
            .map(|meta| {
                meta.iter()
                    .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect()
            }))
    }

    fn copy_to(&self, src: &str, dst: &str) -> anyhow::Result<bool> {
        let output = std::process::Command::new(&self.path)
            .args(["copyto", src, dst])
            .output()
            .context("failed to execute rclone copyto")?;

        Ok(output.status.success())
    }

    fn list_remotes(&self) -> anyhow::Result<Vec<(String, String)>> {
        let output = std::process::Command::new(&self.path)
            .args(["listremotes", "--long"])
            .output()
            .context("failed to execute rclone listremotes")?;

        if !output.status.success() {
            anyhow::bail!(
                "rclone listremotes failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        Ok(parse_remotes(&String::from_utf8_lossy(&output.stdout)))
    }

    fn features(&self, remote_name: &str) -> anyhow::Result<BTreeSet<String>> {
        let target = format!("{}:", remote_name);

        crate::log_trace!("{} backend features {}", self.path, target);

        let output = std::process::Command::new(&self.path)
            .args(["backend", "features", &target])
            .output()
            .context("failed to execute rclone backend features")?;

        if !output.status.success() {
            anyhow::bail!(
                "rclone backend features failed for '{}': {}",
                remote_name,
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        parse_features(&output.stdout)
    }

    fn list(&self, remote_path: &str) -> anyhow::Result<Vec<String>> {
        let output = std::process::Command::new(&self.path)
            .args(["lsf", remote_path])
            .output()
            .context("failed to execute rclone lsf")?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_string)
            .collect())
    }

    fn purge(&self, remote_path: &str) -> anyhow::Result<()> {
        let output = std::process::Command::new(&self.path)
            .args(["purge", remote_path])
            .env("RCLONE_DRIVE_USE_TRASH", "false")
            .output()
            .with_context(|| format!("failed to purge remote path: {}", remote_path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            crate::log_warn!("failed to purge remote path: {} ({})", remote_path, stderr);
        }

        Ok(())
    }

    fn read_file(&self, remote_path: &str) -> anyhow::Result<Option<Vec<u8>>> {
        crate::log_trace!("{} cat {}", self.path, remote_path);

        let output = std::process::Command::new(&self.path)
            .args(["cat", remote_path])
            .output()
            .with_context(|| format!("failed to read remote file: {}", remote_path))?;

        Ok(output.status.success().then_some(output.stdout))
    }

    fn delete_file(&self, remote_path: &str) -> anyhow::Result<()> {
        let output = std::process::Command::new(&self.path)
            .args(["deletefile", remote_path])
            .output()
            .with_context(|| format!("failed to delete remote file: {}", remote_path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            crate::log_warn!("failed to delete remote file: {} ({})", remote_path, stderr);
        }

        Ok(())
    }
}

/// Parses `rclone listremotes --long` output (`name:  type` per line).
pub(super) fn parse_remotes(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?.trim_end_matches(':');
            let provider = parts.next()?;

            Some((name.to_string(), provider.to_string()))
        })
        .collect()
}

/// Parses `rclone backend features` JSON into the names of the features set
/// to `true`.
pub(super) fn parse_features(json: &[u8]) -> anyhow::Result<BTreeSet<String>> {
    let value: serde_json::Value =
        serde_json::from_slice(json).context("failed to parse rclone features output")?;

    let features = value
        .get("Features")
        .and_then(|features| features.as_object())
        .context("rclone features output has no Features object")?;

    Ok(features
        .iter()
        .filter(|(_, enabled)| enabled.as_bool() == Some(true))
        .map(|(name, _)| name.clone())
        .collect())
}

#[cfg(test)]
mod tests;
