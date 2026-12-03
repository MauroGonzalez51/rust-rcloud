//! The production [`RcloneRunner`]: spawns the real `rclone` binary.

use crate::ports::RcloneRunner;
use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet};

/// Fixed transfer flags applied to every [`RcloneRunner::transfer`] call.
const TRANSFER_FLAGS: &[&str] = &["--progress", "--checksum", "--transfers=8", "--checkers=16"];

/// Runs `rclone` by spawning the real binary at `path`.
#[derive(Clone)]
pub struct ProcessRcloneRunner {
    path: String,
}

impl ProcessRcloneRunner {
    /// Creates a runner that spawns the `rclone` binary at `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }
}

impl RcloneRunner for ProcessRcloneRunner {
    fn transfer(
        &self,
        src: &str,
        dst: &str,
        metadata: &[(&str, &str)],
        overwrite: bool,
    ) -> anyhow::Result<std::process::ExitStatus> {
        // `copyto` preserves the destination name for a single file; `copy`
        // mirrors a directory's contents.
        let verb = match std::path::Path::new(src).is_file() {
            true => "copyto",
            false => "copy",
        };

        let mut args = vec![verb.to_string(), src.to_string(), dst.to_string()];
        args.extend(TRANSFER_FLAGS.iter().map(|f| f.to_string()));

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

        std::process::Command::new(&self.path)
            .args(&args)
            .status()
            .context("failed to spawn rclone process")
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
