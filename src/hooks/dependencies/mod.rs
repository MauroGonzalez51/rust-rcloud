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

    /// Reads the whole content of the single file at `remote_path` via `cat`.
    /// Returns `Ok(None)` when the file does not exist.
    fn read_file(&self, remote_path: &str) -> anyhow::Result<Option<Vec<u8>>>;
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

mod password;
mod rclone;
#[cfg(test)]
mod tests;

pub use password::InteractivePasswordProvider;
pub use rclone::ProcessRcloneRunner;
