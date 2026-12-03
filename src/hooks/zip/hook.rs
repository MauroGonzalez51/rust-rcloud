use crate::{
    config::prelude::{AppConfig, Hook},
    define_hook,
    hooks::prelude::{HookContext, PayloadKind, PayloadShape, StateLocation},
};

/// How the zipped payload is laid out on the remote.
///
/// A property of the remote data, not of a direction: push produces it and
/// pull consumes it, so both configs carry the same value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ZipLayout {
    /// One `.zip` archive. Any change re-uploads the whole archive.
    #[default]
    Archive,
    /// A directory with one `.zst` per file. Only changed files upload.
    Files,
}

impl std::fmt::Display for ZipLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ZipLayout::Archive => write!(f, "Archive (a single .zip, re-uploaded whole)"),
            ZipLayout::Files => write!(f, "Files (one .zst per file, only changed files upload)"),
        }
    }
}

define_hook!(ZipHook {
    level: Option<i64>,
    exclude: Option<Vec<String>>,
    #[serde(default)]
    layout: ZipLayout,
});

/// Compresses (push) or extracts (pull) the context path with Zstd.
///
/// With [`ZipLayout::Archive`], push packs the source into a single archive and
/// records a
/// [`ZipChecksum`](crate::hooks::prelude::HookContextMetadata::ZipChecksum);
/// pull unpacks it into a temp directory. With [`ZipLayout::Files`], push
/// compresses every file into its own `.zst` under a mirrored directory and
/// pull restores them.
impl Hook for ZipHook {
    /// Zip needs nothing from the outside world.
    type Acquired = ();

    fn acquire(&self, _ctx: &HookContext) -> anyhow::Result<()> {
        Ok(())
    }

    fn transform(
        &self,
        ctx: HookContext,
        cfg: &AppConfig,
        _acquired: (),
    ) -> anyhow::Result<HookContext> {
        anyhow::ensure!(
            ctx.file_exists(),
            "source file does not exists: {:?}",
            ctx.path
        );

        self.process_path(&ctx, cfg)
    }

    /// Archive: one `<name>.zip` object. Files: a directory keeping its name,
    /// one `.zst` per file, state in a marker.
    fn shape(&self, shape: PayloadShape) -> PayloadShape {
        match self.layout {
            ZipLayout::Archive => PayloadShape {
                name: format!("{}.zip", shape.name),
                kind: PayloadKind::Object,
            },
            ZipLayout::Files => PayloadShape {
                name: shape.name,
                kind: PayloadKind::Tree {
                    object_suffix: super::files::FILE_SUFFIX.to_string(),
                    state: StateLocation::Marker,
                },
            },
        }
    }
}
