//! Entry point of the Zip hook: picks the layout and holds what both share.

use super::files::FILE_SUFFIX;
use crate::{
    config::prelude::{AppConfig, HookExecType},
    hooks::prelude::{HookContext, HookContextMetadata, ZipHook, ZipLayout},
    utils,
};
use anyhow::Context;
use std::path::PathBuf;

pub(super) const EXTRACT_PREFIX: &str = "rcloud-extract-";

impl ZipHook {
    pub(super) fn build_exclude_set(&self) -> anyhow::Result<Option<globset::GlobSet>> {
        match &self.exclude {
            Some(patterns) if !patterns.is_empty() => {
                let mut builder = globset::GlobSetBuilder::new();

                for pattern in patterns {
                    builder.add(
                        globset::Glob::new(pattern)
                            .with_context(|| format!("invalid glob pattern: {}", pattern))?,
                    );
                }

                Ok(Some(builder.build().context("failed to build glob set")?))
            }
            _ => Ok(None),
        }
    }

    pub(super) fn scratch_dir(prefix: &str, cfg: &AppConfig) -> anyhow::Result<PathBuf> {
        let dir = match utils::Directories::tempdir(cfg.core.temp_path.clone())? {
            Some(directory) => tempfile::Builder::new()
                .prefix(prefix)
                .tempdir_in(directory)
                .context("failed to create temp dir in custom path")?,
            None => tempfile::Builder::new()
                .prefix(prefix)
                .tempdir()
                .context("failed to create system temp dir")?,
        };

        Ok(dir.keep())
    }

    pub fn process_path(&self, ctx: &HookContext, cfg: &AppConfig) -> anyhow::Result<HookContext> {
        match (self.exec, self.layout) {
            (HookExecType::Push, ZipLayout::Archive) => {
                let (path, checksum) = self.compress(&ctx.path, cfg)?;

                Ok(ctx
                    .with_path(path)
                    .with_metadata(HookContextMetadata::ZipChecksum, checksum))
            }
            (HookExecType::Push, ZipLayout::Files) => {
                Ok(ctx.with_path(self.compress_files(&ctx.path, cfg)?))
            }
            (HookExecType::Pull, ZipLayout::Archive) => {
                anyhow::ensure!(
                    ctx.path.is_file(),
                    "expected a .zip archive but the remote holds a directory. \
                     the hook is configured with layout Archive; was the path pushed with layout Files?"
                );

                Ok(ctx.with_path(self.decompress(&ctx.path, cfg)?))
            }
            (HookExecType::Push, ZipLayout::Pool) => {
                anyhow::bail!("a Pool push needs the engine to say where it is going")
            }
            (HookExecType::Pull, ZipLayout::Pool) => {
                anyhow::ensure!(
                    ctx.path.is_dir(),
                    "expected a directory of shard archives but the remote holds a single file. \
                     the hook is configured with layout Pool; was the path pushed with layout Archive?"
                );

                Ok(ctx.with_path(self.decompress_pool(&ctx.path, cfg)?))
            }
            (HookExecType::Pull, ZipLayout::Files) => {
                anyhow::ensure!(
                    ctx.path.is_dir(),
                    "expected a directory of {} files but the remote holds a single file. \
                     the hook is configured with layout Files; was the path pushed with layout Archive?",
                    FILE_SUFFIX
                );

                Ok(ctx.with_path(self.decompress_files(&ctx.path, cfg)?))
            }
        }
    }
}
