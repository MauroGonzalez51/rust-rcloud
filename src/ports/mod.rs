//! What the engine and the hooks need from the outside world.
//!
//! Traits, each with a production adapter (`rclone`, `prompts`) and a
//! test double. This module depends on nothing but `std` and `anyhow`.

use std::collections::{BTreeMap, BTreeSet};

/// Runs `rclone` subcommands on behalf of the pipeline.
///
/// The method set is deliberately semantic (one method per operation the code
/// actually performs) rather than a generic "run these args" call: it keeps
/// every rclone-specific string, flag, and environment variable in one place
/// (the production implementation) instead of scattered across call sites.
pub trait RcloneRunner: Send + Sync {
    /// Transfers `src` to `dst`: a single file keeps its destination name, a
    /// directory has its contents mirrored. Fixed transfer settings (checksum
    /// comparison, parallelism) are applied by the implementation. Each
    /// `(key, value)` in `metadata` is stored as user metadata on the uploaded
    /// object (empty means none). With `overwrite`, an identical destination is
    /// rewritten instead of skipped, so changed metadata lands on it.
    ///
    /// A transfer that ran and failed is `Ok` with an unsuccessful outcome; `Err`
    /// means rclone could not be run at all.
    fn transfer(
        &self,
        src: &str,
        dst: &str,
        metadata: &[(&str, &str)],
        overwrite: bool,
    ) -> anyhow::Result<TransferOutcome>;

    /// Reads the metadata of the single object at `remote_path`. Returns `Ok(None)` when the object does not exist
    /// or the remote reports no metadata.
    fn metadata(&self, remote_path: &str) -> anyhow::Result<Option<BTreeMap<String, String>>>;

    /// Copies `src` to `dst` silently (no progress). Returns `Ok(true)` when
    /// the copy succeeded and `Ok(false)` when it did not, e.g. the source does
    /// not exist. Used for remote backup replicas.
    fn copy_to(&self, src: &str, dst: &str) -> anyhow::Result<bool>;

    /// Lists the remotes configured in rclone as `(name, provider)` pairs. The names carry no trailing colon.
    fn list_remotes(&self) -> anyhow::Result<Vec<(String, String)>>;

    /// Reads the features the backend of `remote_name` reports as supported. Only the names of features set to `true` are
    /// returned.
    fn features(&self, remote_name: &str) -> anyhow::Result<BTreeSet<String>>;

    /// Lists the entries under `remote_path`, one string per entry. Returns an
    /// empty vector when the path does not exist. The caller parses or displays
    /// them.
    fn list(&self, remote_path: &str) -> anyhow::Result<Vec<String>>;

    /// Deletes `remote_path` and everything under it, bypassing the drive trash.
    /// A failed deletion is logged, not fatal; only a failure to run rclone
    /// returns an error.
    fn purge(&self, remote_path: &str) -> anyhow::Result<()>;

    /// Deletes the single object at `remote_path`. The drive trash stays
    /// enabled, so a wrong deletion is recoverable. A failed deletion is logged,
    /// not fatal; only a failure to run rclone returns an error.
    fn delete_file(&self, remote_path: &str) -> anyhow::Result<()>;

    /// Reads the whole content of the single file at `remote_path`. Returns `Ok(None)` when the file does not exist.
    fn read_file(&self, remote_path: &str) -> anyhow::Result<Option<Vec<u8>>>;
}

/// How a finished transfer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferOutcome {
    success: bool,
}

impl TransferOutcome {
    #[must_use]
    pub fn new(success: bool) -> Self {
        Self { success }
    }

    /// Whether every file was transferred.
    #[must_use]
    pub fn success(self) -> bool {
        self.success
    }
}

/// How far a transfer has got, as `rclone` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferStats {
    /// Bytes transferred so far.
    pub bytes: u64,
    /// Bytes to transfer in total; it can grow while `rclone` is still listing.
    pub total_bytes: u64,
}

/// Where the progress of one running transfer is shown. Dropping it ends the
/// display.
pub trait TransferProgress: Send {
    fn update(&mut self, stats: &TransferStats);
}

/// Decides whether a transfer shows a bar of its own and creates it. The runner
/// reports through it; the engine never sees it.
pub trait TransferObserver: Send + Sync {
    /// Whether a bar may be drawn right now (a terminal, no `-v`). When not, the
    /// transfer keeps `rclone`'s own display.
    fn wants_bar(&self) -> bool;

    /// A bar for one transfer that is about to start.
    fn begin(&self) -> Box<dyn TransferProgress>;
}

/// A live progress indicator; dropping it ends its display.
pub trait ProgressIndicator: Send {}

/// Creates progress indicators for long-running sync steps.
pub trait ProgressObserver: Send + Sync {
    fn spinner(&self, message: &str) -> Box<dyn ProgressIndicator>;
    fn hook_sequence(&self, total: u64) -> Box<dyn HookExecutionProgress>;
}

/// Reports which hook is running in an ordered hook pipeline.
pub trait HookExecutionProgress: Send {
    fn set_hook(&self, position: u64, name: &str);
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

/// Decides which user metadata a push attaches to the remote object.
///
/// Production asks on the terminal (`prompts`); tests answer with a fixed
/// list. Push calls it only after the hash gate says a push is needed.
pub trait MetadataResolver: Send + Sync {
    /// Reconciles the user metadata `remote` already holds with `requested`
    /// (`--metadata`; `None` means the caller gave none and the resolver may
    /// ask). Returns the entries to attach, empty values being tombstones.
    fn resolve(
        &self,
        remote: &BTreeMap<String, String>,
        requested: Option<&[(String, String)]>,
    ) -> anyhow::Result<Vec<(String, String)>>;
}

/// Asks the user a yes/no question the engine cannot answer on its own.
///
/// Production asks on the terminal (`prompts`); tests answer with a fixed
/// value. Without a terminal it fails rather than guessing.
pub trait Confirmer: Send + Sync {
    /// Whether the user agrees to `message`.
    fn confirm(&self, message: &str) -> anyhow::Result<bool>;
}
