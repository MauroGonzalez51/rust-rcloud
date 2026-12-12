//! The impure capabilities threaded through the hook pipeline.
//!
//! Hooks need two: running the `rclone` binary and acquiring the encryption
//! password. They are the [`RcloneRunner`] and [`PasswordProvider`] ports,
//! injected via [`HookDependencies`] on the
//! [`HookContext`](crate::hooks::prelude::HookContext), so a full
//! `Hook::process` can run without a terminal or a real `rclone`. Production
//! builds them once, in `cli::run`.

use crate::ports::{PasswordProvider, ProgressObserver, RcloneRunner};
use std::sync::Arc;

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
    /// Reports which hook is running, when progress display is available.
    pub progress: Option<Arc<dyn ProgressObserver>>,
}

impl std::fmt::Debug for HookDependencies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookDependencies")
            .field("rclone", &"<dyn RcloneRunner>")
            .field("password", &"<dyn PasswordProvider>")
            .field(
                "progress",
                &self.progress.as_ref().map(|_| "<dyn ProgressObserver>"),
            )
            .finish()
    }
}
