use crate::{
    config::prelude::AppConfig,
    hooks::prelude::{
        BackupHook, BackupHookConfig, EncryptionHook, EncryptionHookConfig, HookContext,
        PayloadShape, ZipHook, ZipHookConfig,
    },
    register_hooks,
};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// A single transformation applied to a path during a sync operation.
///
/// Hooks form an ordered pipeline. On push they run in declaration order
/// before the content is uploaded; on pull they run in reverse order after
/// the content is downloaded. Each hook receives the current [`HookContext`],
/// transforms the referenced path (compress, encrypt, back up, ...), and
/// returns an updated context whose `path` points at the transformed output.
///
/// The work is split into two phases so the pure core can be tested without
/// mocks:
/// - [`acquire`](Hook::acquire): the **impure** phase — obtains from the outside
///   world whatever the transform needs as data (a password prompt, credential
///   validation, ...). Returns [`Acquired`](Hook::Acquired).
/// - [`transform`](Hook::transform): the **pure** phase — rewrites the context
///   using the already-acquired value. It must not prompt or shell out; every
///   external input arrives through `acquired`.
///
/// Hooks that need no external input use `Acquired = ()` and an empty
/// `acquire`. The [`process`](Hook::process) default composes the two phases and
/// is not normally overridden.
///
/// Because [`Acquired`](Hook::Acquired) is an associated type, `Hook` is **not**
/// object-safe: the pipeline dispatches through
/// [`HookConfig::process`](crate::config::hook_config::HookConfig) (a match over
/// the concrete hook kinds) instead of `Box<dyn Hook>`.
///
/// Implementors must be `Send + Sync` because a context may be shared across
/// threads, and `Debug` so pipelines can be logged.
///
/// # Errors
/// Returns an error if acquisition or transformation fails (prompt cancelled,
/// missing source, I/O error, invalid configuration, ...). A failing hook
/// aborts the whole sync.
pub trait Hook: std::fmt::Debug + Send + Sync {
    /// Data the hook obtains from the outside world before transforming.
    ///
    /// `()` for pure hooks (Zip, Backup); the validated password (`String`) for
    /// Encryption.
    type Acquired;

    /// Impure phase: obtains [`Acquired`](Hook::Acquired) from the outside world.
    ///
    /// This is where prompts, credential reads, and validation against external
    /// state belong. Hooks needing nothing return `Ok(())`.
    fn acquire(&self, ctx: &HookContext) -> anyhow::Result<Self::Acquired>;

    /// Pure phase: transforms `ctx` using the already-obtained `acquired`.
    ///
    /// Must not touch the outside world (no prompts, no process spawning that
    /// isn't already an injected dependency): every external input arrives via
    /// `acquired`. This is the part exercised directly in tests.
    ///
    /// `cfg` provides application-wide settings such as the temp directory.
    fn transform(
        &self,
        ctx: HookContext,
        cfg: &AppConfig,
        acquired: Self::Acquired,
    ) -> anyhow::Result<HookContext>;

    /// How this hook changes what ends up on the remote: the name, whether the
    /// payload is one object or a tree of per-file objects, and where rcloud
    /// keeps its state. The default leaves the shape as it is, which is right
    /// for a hook that only copies or inspects (Backup).
    ///
    /// Pure: it must not touch the outside world. The engine reads the folded
    /// result and never matches on a hook kind.
    fn shape(&self, shape: PayloadShape) -> PayloadShape {
        shape
    }

    /// Composes [`acquire`](Hook::acquire) then [`transform`](Hook::transform).
    /// Not normally overridden.
    fn process(&self, ctx: HookContext, cfg: &AppConfig) -> anyhow::Result<HookContext> {
        let acquired = self.acquire(&ctx)?;
        self.transform(ctx, cfg, acquired)
    }
}

/// The set of hook kinds known to the application.
///
/// This enum is the runtime discriminator used by the CLI/TUI to select which
/// hook to configure. The associated config/hook types and metadata (filename
/// impact, descriptions, shared-config support) are wired up by the
/// [`crate::register_hooks!`] macro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hooks {
    /// Compress with Zstd into a single archive.
    Zip,
    /// Create rotated backup replicas on local and/or remote storage.
    Backup,
    /// Encrypt/decrypt with AES-256-GCM using an Argon2-derived key.
    Encryption,
}

impl Hooks {
    /// Every hook kind, in menu order.
    pub const ALL: [Hooks; 3] = [Hooks::Zip, Hooks::Backup, Hooks::Encryption];
}

impl std::fmt::Display for Hooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Hooks::Zip => write!(f, "Zip"),
            Hooks::Backup => write!(f, "Backup"),
            Hooks::Encryption => write!(f, "Encryption"),
        }
    }
}

/// Direction a hook runs in, and by extension the direction of a sync.
///
/// `Push` transforms local content on its way up to the remote; `Pull`
/// reverses the transformation on content coming back down.
#[derive(Debug, Clone, Serialize, Deserialize, Copy, PartialEq, ValueEnum)]
pub enum HookExecType {
    /// Local -> remote (upload).
    Push,
    /// Remote -> local (download).
    Pull,
}

impl std::fmt::Display for HookExecType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HookExecType::Push => write!(f, "Push"),
            HookExecType::Pull => write!(f, "Pull"),
        }
    }
}

register_hooks! {
    Zip {
        config: ZipHookConfig,
        hook: ZipHook,
        enum_type: Hooks::Zip,
        modifies_name: true,
        share_config: true,
        display: |cfg: &ZipHookConfig, f: &mut std::fmt::Formatter| match cfg.layout {
            crate::hooks::prelude::ZipLayout::Pool => write!(f, "Zip(level: {:?}, layout: Pool, shards: {})", cfg.level, cfg.shards),
            layout => write!(f, "Zip(level: {:?}, layout: {:?})", cfg.level, layout),
        },
        push_desc: "Compress the file/folder before uploading",
        pull_desc: "Extract the file/folder after downloading",
    },
    Backup {
        config: BackupHookConfig,
        hook: BackupHook,
        enum_type: Hooks::Backup,
        modifies_name: false,
        share_config: false,
        display: |cfg: &BackupHookConfig, f: &mut std::fmt::Formatter| write!(f, "Backup(replicas: {})", cfg.replicas),
        push_desc: "Create a backup copy on Local/Remote",
        pull_desc: "Create a backup copy on Local/Remote",
    },
    Encryption {
        config: EncryptionHookConfig,
        hook: EncryptionHook,
        enum_type: Hooks::Encryption,
        modifies_name: true,
        share_config: true,
        display: |_cfg: &EncryptionHookConfig, f: &mut std::fmt::Formatter| write!(f, "Encryption"),
        push_desc: "Encrypt Path",
        pull_desc: "Decrypt Path",
    }
}
