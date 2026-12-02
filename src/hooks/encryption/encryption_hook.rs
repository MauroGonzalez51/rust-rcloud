//! Applies the Encryption hook to a path: a single file or a whole directory,
//! one output file per input file. The cryptography lives in `crypto.rs`.

use crate::{
    config::prelude::{AppConfig, HookExecType},
    hooks::prelude::{EncryptionHook, HookContext},
    log_info, utils,
};
use anyhow::Context;
use std::{
    fs,
    path::{Path, PathBuf},
};

const ENCRYPTION_PREFIX: &str = "rcloud-encrypted-";

impl EncryptionHook {
    fn process_file(
        &self,
        source: &PathBuf,
        password: &str,
        output_dir: &Path,
    ) -> anyhow::Result<()> {
        let data =
            std::fs::read(source).with_context(|| format!("failed to read file: {:?}", source))?;

        let processed = match self.exec {
            HookExecType::Push => self.encrypt(&data, password)?,
            HookExecType::Pull => self.decrypt(&data, password)?,
        };

        let file_name = source.file_name().context("failed to get file name")?;
        let file_name = file_name.to_string_lossy();

        let new_name = match self.exec {
            HookExecType::Push => format!("{}.enc", file_name),
            HookExecType::Pull => {
                if let Some(stripped) = file_name.strip_suffix(".enc") {
                    stripped.to_string()
                } else {
                    file_name.into_owned()
                }
            }
        };

        let output_path = output_dir.join(new_name);

        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!(
                    "failed to create parent directory {} for {}",
                    parent.display(),
                    source.display()
                )
            })?;
        }

        fs::write(&output_path, processed)
            .with_context(|| format!("failed to write processed file: {:?}", output_path))?;

        match self.exec {
            HookExecType::Push => log_info!("encrypted {:?} -> {:?}", source, output_path),
            HookExecType::Pull => log_info!("decrypted {:?} -> {:?}", source, output_path),
        }

        Ok(())
    }

    fn process_directory(
        &self,
        source: &PathBuf,
        password: &str,
        output_dir: &Path,
    ) -> anyhow::Result<()> {
        for entry in walkdir::WalkDir::new(source)
            .into_iter()
            .filter_map(Result::ok)
        {
            let entry_path = entry.path();
            if entry_path == source {
                continue;
            }

            let relative_path = entry_path
                .strip_prefix(source)
                .context("failed to build relative path")?;

            let output_path = output_dir.join(relative_path);

            if entry.file_type().is_dir() {
                fs::create_dir_all(&output_path).with_context(|| {
                    format!("failed to create directory: {}", output_path.display())
                })?;

                continue;
            }

            if entry.file_type().is_file() {
                let parent = relative_path.parent().unwrap_or(Path::new(""));
                let target_dir = output_dir.join(parent);
                self.process_file(&entry_path.to_path_buf(), password, &target_dir)?;
            }
        }

        Ok(())
    }

    pub fn process_path(
        &self,
        ctx: &HookContext,
        cfg: &AppConfig,
        password: &str,
    ) -> anyhow::Result<PathBuf> {
        let tempdir = match utils::Directories::tempdir(cfg.core.temp_path.clone())? {
            Some(directory) => tempfile::Builder::new()
                .prefix(ENCRYPTION_PREFIX)
                .tempdir_in(&directory)
                .with_context(|| {
                    format!("failed to create temp directory in {}", directory.display())
                })?,
            None => tempfile::Builder::new()
                .prefix(ENCRYPTION_PREFIX)
                .tempdir()
                .context("failed to create temp directory")?,
        };

        if ctx.path.is_dir() {
            let dir_name = ctx
                .path
                .file_name()
                .context("failed to resolve directory name")?
                .to_string_lossy();

            let normalized_dir_name = match self.exec {
                HookExecType::Push => dir_name.into_owned(),
                HookExecType::Pull => dir_name
                    .strip_suffix(".enc")
                    .map(str::to_string)
                    .unwrap_or_else(|| dir_name.into_owned()),
            };

            let output_root = tempdir.path().join(&normalized_dir_name);
            fs::create_dir_all(&output_root).with_context(|| {
                format!(
                    "failed to create root directory {} in temp output",
                    output_root.display()
                )
            })?;

            self.process_directory(&ctx.path, password, &output_root)?;

            return Ok(tempdir.keep().join(normalized_dir_name));
        }

        self.process_file(&ctx.path, password, tempdir.path())?;
        let kept_dir = tempdir.keep();

        let entries: Vec<_> = std::fs::read_dir(&kept_dir)?
            .map(|e| e.unwrap().path())
            .collect();

        if entries.len() == 1 {
            return Ok(entries[0].clone());
        }

        Ok(kept_dir)
    }
}
