use crate::{
    cli::commands::sync::utils,
    config::prelude::{AppConfig, HookConfig, HookExecType, PathConfig, Registry, Remote},
    hooks::prelude::{HookContext, HookContextMetadata},
    log_debug, log_info, log_success, log_warn,
    utils::hash,
};
use anyhow::Context;
use std::path::PathBuf;

/// Path-related inputs for a push.
pub struct PushOptionsPaths<'a> {
    /// Path to the `rclone` executable.
    pub rclone: &'a str,
    /// Target remote.
    pub remote: &'a Remote,
    /// Path configuration being pushed.
    pub path_config: &'a PathConfig,
}

/// Inputs for [`push`].
pub struct PushOptions<'a> {
    /// Application configuration.
    pub config: &'a AppConfig,
    /// Shared registry (updated with the new hash on success).
    pub registry: std::sync::Arc<std::sync::Mutex<Registry>>,
    /// Path/remote/rclone inputs.
    pub paths: PushOptionsPaths<'a>,
    /// Push hooks, applied in order.
    pub hooks: &'a [HookConfig],
    /// Skip the unchanged-content check when `true`.
    pub force: &'a bool,
    /// Extra user metadata attached to the remote object, besides the hash.
    /// `None` asks interactively, once the push is known to be needed.
    pub metadata: Option<&'a [(String, String)]>,
}

/// Pushes a configured path to its remote.
///
/// Steps:
/// 1. Hash the local content and, unless `force`, skip when it matches the
///    stored hash (nothing changed).
/// 2. Run the push hooks in order over a [`HookContext`], transforming the
///    content (compress, encrypt, back up, ...).
/// 3. Rename the processed output to the hook-adjusted remote filename
///    (see [`compute_remote_filename`](super::compute_remote_filename())).
/// 4. Upload via `rclone` and, on success, persist the new hash in the registry.
///
/// # Errors
/// Returns an error if hashing, a hook, the rename, or the rclone upload fails.
pub fn push(options: PushOptions) -> anyhow::Result<()> {
    log_info!("running pre-transaction hooks");

    let scan = hash::Hash::scan(std::path::Path::new(&options.paths.path_config.local_path))
        .context("failed to calculate content hash")?;
    let processed_hash = scan.hash;

    log_debug!("calculated hash: {}", processed_hash);

    match utils::force(
        &HookExecType::Push,
        options.force,
        options.paths.path_config,
        &processed_hash,
    ) {
        utils::ForceResult::Proceed => {}
        utils::ForceResult::HashMatch => {
            log_warn!("content unchanged (hash match). skipping");
            return Ok(());
        }
        utils::ForceResult::PathNotFound => {
            unreachable!();
        }
    }

    utils::check_hooks(options.hooks, &HookExecType::Push);

    // Loaded before the upload: it is what the remote mirrors right now.
    let previous_files = utils::manifest::load(&options.paths.path_config.id);

    let stores_metadata = utils::marker::stores_metadata(options.paths.remote, options.hooks);

    let dependencies = crate::hooks::prelude::HookDependencies::production(options.paths.rclone);

    let reconciled;
    let extra_metadata: &[(String, String)] = match options.metadata {
        Some(entries) if !entries.is_empty() && !stores_metadata => anyhow::bail!(
            "remote '{}' does not store metadata, cannot use --metadata",
            options.paths.remote.remote_name
        ),
        _ if stores_metadata => {
            let (location, _) = utils::remote_location(
                options.paths.remote,
                options.paths.path_config,
                options.hooks,
            );
            let remote_metadata = utils::marker::remote_metadata(
                dependencies.rclone.as_ref(),
                options.paths.remote,
                &location,
                options.hooks,
            )?
            .unwrap_or_default();

            reconciled = utils::reconcile_metadata(&remote_metadata, options.metadata)?;
            &reconciled
        }
        _ => {
            log_info!(
                "remote '{}' does not store metadata. pull will not be able to skip downloads",
                options.paths.remote.remote_name
            );
            &[]
        }
    };

    let context = utils::execute_hooks(
        HookContext::new(
            PathBuf::from(&options.paths.path_config.local_path),
            dependencies.clone(),
            options.paths.remote,
            options.paths.path_config,
        )
        .with_metadata(HookContextMetadata::CalculatedHash, &processed_hash),
        options.hooks,
        options.config,
    )?;

    let final_name = utils::compute_remote_filename(
        options.hooks,
        std::path::Path::new(&options.paths.path_config.remote_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive"),
    );

    if !context.path.exists() {
        anyhow::bail!("processed file does not exists: {:?}", context.path);
    }

    log_debug!("final_name: {:?}", final_name);

    let final_path = match options.paths.path_config.local_path
        == context
            .path
            .to_str()
            .context("failed to convert context.path to str")?
    {
        true => {
            log_debug!("path unchanged, using original");
            PathBuf::from(&options.paths.path_config.local_path)
        }
        false => {
            log_debug!("path changed by hooks, renaming to final_name");

            let renamed_path = context
                .path
                .parent()
                .with_context(|| format!("failed to get parent path for: {:?}", context.path))?
                .join(&final_name);

            utils::rename_within(&context.path, &renamed_path)?;

            renamed_path
        }
    };

    log_debug!("final_path: {:?}", final_path);

    let remote_dest = if final_name != options.paths.path_config.remote_path {
        let parent = std::path::Path::new(&options.paths.path_config.remote_path)
            .parent()
            .unwrap_or(std::path::Path::new(""));

        format!(
            "{}:{}",
            options.paths.remote.remote_name,
            parent.join(&final_name).to_string_lossy()
        )
    } else {
        format!(
            "{}:{}",
            options.paths.remote.remote_name, options.paths.path_config.remote_path
        )
    };

    let prefixed: Vec<(String, &str)> = extra_metadata
        .iter()
        .map(|(k, v)| (format!("{}{}", utils::USER_METADATA_PREFIX, k), v.as_str()))
        .collect();

    let metadata: Vec<(&str, &str)> = match stores_metadata {
        true => std::iter::once((utils::HASH_METADATA_KEY, processed_hash.as_str()))
            .chain(prefixed.iter().map(|(k, v)| (k.as_str(), *v)))
            .collect(),
        false => Vec::new(),
    };

    // A per-file payload keeps its metadata in the marker, not on every object,
    // so forcing never has to rewrite identical files for it to land.
    let per_file = utils::files_layout(options.hooks);
    let metadata = match per_file {
        true => {
            utils::marker::write(
                &final_path,
                &metadata
                    .iter()
                    .filter(|(_, value)| !value.is_empty())
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect(),
            )?;

            Vec::new()
        }
        false => metadata,
    };

    let status = dependencies.rclone.transfer(
        final_path
            .to_str()
            .context("failed to convert final_path to str")?,
        &remote_dest,
        &metadata,
        *options.force && !per_file,
    )?;

    if !status.success() {
        anyhow::bail!("rclone push sync failed");
    }

    // `rclone copy` never deletes. A directory payload (pushed as-is or as
    // per-file objects) is a mirror, so files that are no longer part of the
    // upload go too: deleted locally, or newly excluded by a hook. Only files
    // the previous manifest knew are touched, never foreign ones.
    if let Some(previous) = &previous_files
        && final_path.is_dir()
    {
        let suffix = match utils::files_layout(options.hooks) {
            true => crate::hooks::zip::files::FILE_SUFFIX,
            false => "",
        };

        let uploaded: std::collections::BTreeSet<String> = walkdir::WalkDir::new(&final_path)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| {
                let relative = e.path().strip_prefix(&final_path).ok()?.to_str()?;
                Some(
                    relative
                        .strip_suffix(suffix)
                        .unwrap_or(relative)
                        .to_string(),
                )
            })
            .collect();

        for file in utils::manifest::removed(previous, &uploaded) {
            log_info!("removing from remote: {}{}", file, suffix);
            dependencies
                .rclone
                .delete_file(&format!("{}/{}{}", remote_dest, file, suffix))?;
        }
    }

    options
        .registry
        .lock()
        .map_err(|e| anyhow::anyhow!("{}", e))?
        .tx(|rgx| {
            if let Some(path) = rgx
                .paths
                .iter_mut()
                .find(|p| p.id == options.paths.path_config.id)
            {
                path.hash = Some(processed_hash);
                path.remote_filename = Some(final_name.clone());
            }
        })
        .context("failed to execute transaction")?;

    utils::manifest::save(&options.paths.path_config.id, &scan.files);

    log_success!(
        "sent to remote {} -> {}",
        options.paths.path_config.local_path,
        remote_dest
    );

    Ok(())
}
