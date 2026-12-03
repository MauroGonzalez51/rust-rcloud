//! [`ZipLayout::Files`](crate::hooks::prelude::ZipLayout::Files): one `.zst` per
//! file under a mirrored directory, so only changed files upload.

use super::zip_hook::EXTRACT_PREFIX;
use crate::{config::prelude::AppConfig, hooks::prelude::ZipHook, log_info};
use anyhow::Context;
use std::{
    fs,
    path::{Path, PathBuf},
};

const FILES_PREFIX: &str = "rcloud-files-";
/// What a `Files` directory calls itself in its marker.
pub const PAYLOAD_ID: &str = "zip-files";
/// Extension of each per-file object.
pub const FILE_SUFFIX: &str = ".zst";
/// zstd's own default, used when the config carries no level.
const DEFAULT_LEVEL: i32 = 3;

impl ZipHook {
    /// Compresses every file under `path` into its own `<relative path>.zst`
    /// inside a fresh directory.
    ///
    /// Each file is encoded independently with a single thread and a fixed
    /// level, so unchanged files yield identical bytes and `rclone --checksum`
    /// skips them on upload.
    pub(super) fn compress_files(&self, path: &Path, cfg: &AppConfig) -> anyhow::Result<PathBuf> {
        anyhow::ensure!(
            path.is_dir(),
            "layout Files needs a directory, got: {:?}",
            path
        );

        let exclude_set = self
            .build_exclude_set()
            .context("failed to build exclude set")?;
        let level = self.level.map_or(DEFAULT_LEVEL, |l| l as i32);
        let output_dir = Self::scratch_dir(FILES_PREFIX, cfg)?;

        for entry in walkdir::WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
        {
            let relative = entry
                .path()
                .strip_prefix(path)
                .context("failed to build relative path")?;

            if let Some(set) = &exclude_set
                && set.is_match(relative)
            {
                log_info!("excluding: {}", relative.display());
                continue;
            }

            let mut target = output_dir.join(relative).into_os_string();
            target.push(FILE_SUFFIX);
            let target = PathBuf::from(target);

            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).context("failed to create dirs")?;
            }

            let mut source = fs::File::open(entry.path())
                .with_context(|| format!("failed to read file: {:?}", entry.path()))?;
            let mut output = fs::File::create(&target)
                .with_context(|| format!("failed to create: {:?}", target))?;

            zstd::stream::copy_encode(&mut source, &mut output, level)
                .with_context(|| format!("failed to compress: {:?}", entry.path()))?;

            log_info!("added: {}", relative.display());
        }

        Ok(output_dir)
    }

    /// Restores a directory produced by [`compress_files`](Self::compress_files).
    /// Entries without the `.zst` suffix are not ours and are skipped, but a
    /// directory holding entries and no `.zst` at all is not this layout, so it
    /// fails instead of restoring an empty result.
    pub(super) fn decompress_files(&self, path: &Path, cfg: &AppConfig) -> anyhow::Result<PathBuf> {
        let output_dir = Self::scratch_dir(EXTRACT_PREFIX, cfg)?;
        let (mut restored, mut skipped) = (0usize, 0usize);

        for entry in walkdir::WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
        {
            let relative = entry
                .path()
                .strip_prefix(path)
                .context("failed to build relative path")?;

            let Some(name) = relative.to_str().and_then(|r| r.strip_suffix(FILE_SUFFIX)) else {
                log_info!("skipping non-{} entry: {}", FILE_SUFFIX, relative.display());
                skipped += 1;
                continue;
            };

            let target = output_dir.join(name);

            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).context("failed to create dirs")?;
            }

            let source = fs::File::open(entry.path())
                .with_context(|| format!("failed to read file: {:?}", entry.path()))?;
            let mut output = fs::File::create(&target)
                .with_context(|| format!("failed to create: {:?}", target))?;

            zstd::stream::copy_decode(source, &mut output)
                .with_context(|| format!("failed to decompress: {:?}", entry.path()))?;

            restored += 1;
        }

        if restored == 0 && skipped > 0 {
            let _ = fs::remove_dir_all(&output_dir);
            anyhow::bail!(
                "no {} files found, the remote does not hold the Files layout. \
                 was the path pushed with layout Archive?",
                FILE_SUFFIX
            );
        }

        Ok(output_dir)
    }
}
