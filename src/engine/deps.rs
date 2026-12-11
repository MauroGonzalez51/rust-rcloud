//! The collaborators the sync engine needs from the outside world.
//!
//! Built once, in `cli::run` (the composition root), and handed down through
//! the `CommandContext`. Tests build their own with doubles and a temporary
//! storage directory.

use crate::{
    hooks::prelude::HookDependencies,
    ports::{
        Confirmer, HookExecutionProgressObserver, MetadataResolver, PasswordProvider, RcloneRunner,
    },
};
use std::{path::PathBuf, sync::Arc};

/// Runner, password provider, metadata resolver, confirmer and where rcloud keeps its
/// per-path state (manifests).
#[derive(Clone)]
pub struct EngineDeps {
    /// Runs `rclone`.
    pub runner: Arc<dyn RcloneRunner>,
    /// Acquires the encryption password.
    pub password: Arc<dyn PasswordProvider>,
    /// Decides the user metadata a push attaches.
    pub metadata: Arc<dyn MetadataResolver>,
    /// Answers the yes/no questions a sync cannot decide alone.
    pub confirm: Arc<dyn Confirmer>,
    /// Reports which hook is running, when progress display is available.
    pub hook_progress: Option<Arc<dyn HookExecutionProgressObserver>>,
    /// Directory holding the manifests (the config directory in production).
    pub storage_dir: PathBuf,
}

impl std::fmt::Debug for EngineDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineDeps")
            .field("storage_dir", &self.storage_dir)
            .field(
                "hook_progress",
                &self
                    .hook_progress
                    .as_ref()
                    .map(|_| "<dyn HookExecutionProgressObserver>"),
            )
            .finish_non_exhaustive()
    }
}

impl EngineDeps {
    /// The subset the hook pipeline reads.
    pub fn hooks(&self) -> HookDependencies {
        HookDependencies {
            rclone: Arc::clone(&self.runner),
            password: Arc::clone(&self.password),
            hook_progress: self.hook_progress.clone(),
        }
    }
}
