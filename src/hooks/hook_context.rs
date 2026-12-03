use crate::config::prelude::{PathConfig, Remote};
use crate::hooks::dependencies::HookDependencies;
use std::path::PathBuf;

/// Keys for values passed between hooks (and between a hook and the sync
/// engine) through [`HookContext::metadata`].
///
/// The metadata map is the side channel hooks use to communicate: for example
/// the Zip hook records a [`ZipChecksum`](HookContextMetadata::ZipChecksum)
/// and the push engine seeds a
/// [`CalculatedHash`](HookContextMetadata::CalculatedHash) used for skip
/// detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HookContextMetadata {
    /// Original local path of the source (set on pull).
    SourceLocalPath,
    /// Original remote path of the source (set on pull).
    SourceRemotePath,
    /// SHA-256 checksum of the produced zip archive.
    ZipChecksum,
    /// Content hash of the source used to skip unchanged syncs.
    CalculatedHash,
}

/// The files of the source as the push sees them, for a hook that decides
/// what changed without reading the files again.
#[derive(Debug, Clone, Default)]
pub struct SourceFiles {
    /// SHA-256 of every file, keyed by path relative to the source.
    pub current: crate::utils::hash::Files,
    /// The same, as of the last successful sync; `None` when there is none.
    pub previous: Option<crate::utils::hash::Files>,
}

/// Where a push is going, for a hook that needs to know what the remote holds
/// before it builds anything.
#[derive(Debug, Clone)]
pub struct PushTarget {
    /// The remote directory or object the payload is uploaded to, as rclone
    /// names it (`drive:backups/docs`).
    pub location: String,
    /// What the whole pipeline leaves there, so a hook names objects as they
    /// will appear (`shard-007.zip.enc` when Encryption follows).
    pub shape: crate::hooks::shape::PayloadShape,
    /// The state the remote marker holds now; `None` when there is none.
    pub state: Option<std::collections::BTreeMap<String, String>>,
    /// Whether the push was forced: nothing is skipped.
    pub force: bool,
}

/// What a hook tells the engine about the payload it produced, beyond the
/// files themselves. Only the engine acts on it, so it stays ignorant of how
/// the hook laid the payload out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PayloadOutcome {
    /// Entries to merge into the state kept on the remote.
    pub state: std::collections::BTreeMap<String, String>,
    /// Remote objects, relative to the payload directory, to delete once the
    /// upload has succeeded.
    pub remove: Vec<String>,
}

/// Mutable state threaded through the hook pipeline for one sync operation.
///
/// `path` is the value each hook reads and rewrites: it starts at the source
/// (local path on push, downloaded temp file on pull) and is replaced by every
/// hook that transforms the content. The remaining fields are read-only
/// context (which remote, which path config, where the `rclone` binary lives).
/// `metadata` is a free-form map for cross-hook communication keyed by
/// [`HookContextMetadata`].
#[derive(Debug, Clone)]
pub struct HookContext {
    /// Current working path. Rewritten by each transforming hook.
    pub path: PathBuf,
    /// Injectable side-effect capabilities (rclone runner, password provider).
    pub dependencies: HookDependencies,
    /// Remote this sync targets.
    pub remote_config: Remote,
    /// Path configuration driving this sync.
    pub path_config: PathConfig,
    /// Cross-hook communication channel keyed by [`HookContextMetadata`].
    pub metadata: std::collections::HashMap<HookContextMetadata, String>,
    /// The source's files (push only).
    pub source: Option<std::sync::Arc<SourceFiles>>,
    /// What a hook reported about the payload it produced.
    pub outcome: Option<PayloadOutcome>,
    /// Where the push is going (push only).
    pub target: Option<std::sync::Arc<PushTarget>>,
}

impl HookContext {
    /// Creates a context rooted at `path` for the given remote/path config.
    pub fn new(
        path: PathBuf,
        dependencies: HookDependencies,
        remote_config: &Remote,
        path_config: &PathConfig,
    ) -> Self {
        Self {
            path,
            metadata: std::collections::HashMap::new(),
            dependencies,
            remote_config: remote_config.clone(),
            path_config: path_config.clone(),
            source: None,
            outcome: None,
            target: None,
        }
    }

    /// Returns a copy that knows where the push is going.
    pub fn with_target(mut self, target: PushTarget) -> Self {
        self.target = Some(std::sync::Arc::new(target));
        self
    }

    /// Returns a copy that carries the source's files.
    pub fn with_source(mut self, source: SourceFiles) -> Self {
        self.source = Some(std::sync::Arc::new(source));
        self
    }

    /// Returns a copy that carries what a hook reports to the engine.
    pub fn with_outcome(mut self, outcome: PayloadOutcome) -> Self {
        self.outcome = Some(outcome);
        self
    }

    /// Returns a copy with `key` set to `value` in the metadata map.
    pub fn with_metadata(mut self, key: HookContextMetadata, value: impl Into<String>) -> Self {
        self.metadata.insert(key, value.into());
        self
    }

    /// Returns a copy with `path` replaced, preserving all other fields and
    /// metadata. This is how hooks hand off their transformed output.
    pub fn with_path(&self, path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            metadata: self.metadata.clone(),
            dependencies: self.dependencies.clone(),
            remote_config: self.remote_config.clone(),
            path_config: self.path_config.clone(),
            source: self.source.clone(),
            outcome: self.outcome.clone(),
            target: self.target.clone(),
        }
    }

    /// Whether the current `path` exists on disk.
    pub fn file_exists(&self) -> bool {
        self.path.exists()
    }
}
