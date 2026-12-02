//! Injectable side-effect capabilities threaded through the hook pipeline.
//!
//! Hooks need two impure capabilities to do their work: running the `rclone`
//! binary and acquiring the encryption password. Rather than calling
//! `std::process::Command` and `inquire` directly inside `Hook::process`
//! (which makes hooks impossible to exercise headless), those effects are
//! expressed as the [`RcloneRunner`] and [`PasswordProvider`] traits and
//! injected via [`HookDependencies`] on the [`HookContext`].
//!
//! Production wires up [`ProcessRcloneRunner`] (spawns the real binary) and
//! [`InteractivePasswordProvider`] (prompts on the terminal). Tests substitute
//! mocks that record calls and return canned results, so a full
//! `Hook::process` can run without a terminal or a real `rclone`.

use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Runs `rclone` subcommands on behalf of the pipeline.
///
/// The method set is deliberately semantic (one method per operation the code
/// actually performs) rather than a generic "run these args" call: it keeps
/// every rclone-specific string, flag, and environment variable in one place
/// (the production implementation) instead of scattered across call sites.
pub trait RcloneRunner: Send + Sync {
    /// Transfers `src` to `dst`, inheriting stdout so `rclone`'s live progress
    /// is visible. Uses `copyto` for files and `copy` for directories. The
    /// fixed transfer flags (`--progress --checksum --transfers=8
    /// --checkers=16`) are applied internally. Each `(key, value)` in
    /// `metadata` is stored as user metadata on the uploaded object (empty
    /// means no metadata flags are passed). With `overwrite`, an identical
    /// destination is rewritten instead of skipped, so changed metadata lands
    /// on it.
    fn transfer(
        &self,
        src: &str,
        dst: &str,
        metadata: &[(&str, &str)],
        overwrite: bool,
    ) -> anyhow::Result<std::process::ExitStatus>;

    /// Reads the metadata of the single object at `remote_path` via
    /// `lsjson --metadata`. Returns `Ok(None)` when the object does not exist
    /// or the remote reports no metadata.
    fn metadata(&self, remote_path: &str) -> anyhow::Result<Option<BTreeMap<String, String>>>;

    /// Copies `src` to `dst` silently (captured, no progress). Returns
    /// `Ok(true)` when the copy succeeded and `Ok(false)` when the source did
    /// not exist (rclone exited non-zero). Used for remote backup replicas.
    fn copy_to(&self, src: &str, dst: &str) -> anyhow::Result<bool>;

    /// Lists the remotes configured in rclone as `(name, provider)` pairs, via
    /// `listremotes --long`. The names carry no trailing colon.
    fn list_remotes(&self) -> anyhow::Result<Vec<(String, String)>>;

    /// Reads the features the backend of `remote_name` reports as supported,
    /// via `backend features`. Only the names of features set to `true` are
    /// returned.
    fn features(&self, remote_name: &str) -> anyhow::Result<BTreeSet<String>>;

    /// Lists entries under `remote_path` via `lsf`, one entry per returned
    /// line. Returns an empty vector when the path does not exist. The caller
    /// parses or displays the lines.
    fn list(&self, remote_path: &str) -> anyhow::Result<Vec<String>>;

    /// Deletes `remote_path` via `purge` (with the drive trash disabled). A
    /// failed deletion is logged, not fatal; only a spawn failure returns an
    /// error.
    fn purge(&self, remote_path: &str) -> anyhow::Result<()>;

    /// Deletes the single object at `remote_path` via `deletefile`. The drive
    /// trash stays enabled, so a wrong deletion is recoverable. A failed
    /// deletion is logged, not fatal; only a spawn failure returns an error.
    fn delete_file(&self, remote_path: &str) -> anyhow::Result<()>;
}

/// Acquires the encryption password.
///
/// This only *obtains* the secret (a terminal prompt in production, a fixed
/// value in tests). Verifying it against the stored Argon2 hash is a separate,
/// pure step owned by the encryption hook, so this trait needs no knowledge of
/// the hash.
pub trait PasswordProvider: Send + Sync {
    /// Returns the password to encrypt/decrypt with.
    fn get(&self) -> anyhow::Result<String>;
}

/// The impure capabilities a hook pipeline needs, injected via the
/// [`HookContext`](crate::hooks::prelude::HookContext).
///
/// Both fields are always present: the providers are cheap to construct and do
/// nothing until invoked, so there is no need to make the password optional for
/// pipelines that happen not to encrypt.
#[derive(Clone)]
pub struct HookDependencies {
    /// Runs `rclone` subcommands.
    pub rclone: Arc<dyn RcloneRunner>,
    /// Acquires the encryption password.
    pub password: Arc<dyn PasswordProvider>,
}

impl std::fmt::Debug for HookDependencies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookDependencies")
            .field("rclone", &"<dyn RcloneRunner>")
            .field("password", &"<dyn PasswordProvider>")
            .finish()
    }
}

impl HookDependencies {
    /// Builds the production dependency set: a [`ProcessRcloneRunner`] spawning
    /// the binary at `rclone_path` and an [`InteractivePasswordProvider`].
    pub fn production(rclone_path: impl Into<String>) -> Self {
        Self {
            rclone: Arc::new(ProcessRcloneRunner::new(rclone_path)),
            password: Arc::new(InteractivePasswordProvider),
        }
    }
}

// --- Production implementations --------------------------------------------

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
fn parse_remotes(output: &str) -> Vec<(String, String)> {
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
fn parse_features(json: &[u8]) -> anyhow::Result<BTreeSet<String>> {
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
mod tests {
    use super::{parse_features, parse_remotes};

    #[test]
    fn parses_remotes_with_providers() {
        let parsed = parse_remotes("drive: drive \nbackup:   s3\n");

        assert_eq!(
            parsed,
            vec![
                ("drive".to_string(), "drive".to_string()),
                ("backup".to_string(), "s3".to_string())
            ]
        );
    }

    #[test]
    fn keeps_only_enabled_features() {
        let json = br#"{"Name":"drive","Features":{"Copy":true,"Move":false,"UserMetadata":true}}"#;
        let features = parse_features(json).unwrap();

        assert!(features.contains("Copy"));
        assert!(features.contains("UserMetadata"));
        assert!(!features.contains("Move"));
    }

    #[test]
    fn rejects_output_without_features() {
        assert!(parse_features(br#"{"Name":"drive"}"#).is_err());
        assert!(parse_features(b"not json").is_err());
    }
}

/// Prompts for the encryption password on the terminal.
#[derive(Clone, Default)]
pub struct InteractivePasswordProvider;

impl PasswordProvider for InteractivePasswordProvider {
    fn get(&self) -> anyhow::Result<String> {
        inquire::Password::new("Encryption password")
            .without_confirmation()
            .with_display_mode(inquire::PasswordDisplayMode::Masked)
            .prompt()
            .context("failed to read password input")
    }
}
