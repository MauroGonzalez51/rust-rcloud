use crate::{
    cli::commands::sync::utils,
    config::{
        prelude::{AppConfig, HookConfig, HookExecType, PathConfig, Registry},
        remote::Remote,
    },
    hooks::prelude::{HookContext, HookContextMetadata},
    log_debug, log_info, log_success, log_warn,
    utils::hash,
};
use anyhow::Context;

/// Path-related inputs for a pull.
pub struct PullOptionsPaths<'a> {
    /// Path to the `rclone` executable.
    pub rclone: &'a str,
    /// Source remote.
    pub remote: &'a Remote,
    /// Path configuration being pulled.
    pub path_config: &'a PathConfig,
}

/// Inputs for [`pull`].
pub struct PullOptions<'a> {
    /// Application configuration.
    pub config: &'a AppConfig,
    /// Shared registry (updated with the new hash on success).
    pub registry: std::sync::Arc<std::sync::Mutex<Registry>>,
    /// Path/remote/rclone inputs.
    pub paths: PullOptionsPaths<'a>,
    /// Pull hooks (applied in reverse of the push order).
    pub hooks: &'a [HookConfig],
    /// Skip the unchanged-content check when `true`.
    pub force: &'a bool,
    /// Remove the local destination before writing when `true`.
    pub clean: &'a bool,
}

/// Pulls a configured path from its remote to local storage.
///
/// Steps:
/// 1. Download the remote content into a temp directory via `rclone`.
/// 2. Run the pull hooks in reverse order (undoing the push pipeline:
///    decrypt, extract, ...).
/// 3. Hash the result and, unless `force`, skip when it matches the stored
///    hash. If `clean` is set, clear the destination first.
/// 4. Move the processed content to the local path and persist the new hash.
///
/// # Errors
/// Returns an error if the download, a hook, or the local move fails.
pub fn pull(options: PullOptions) -> anyhow::Result<()> {
    let temp_dir = tempfile::tempdir().context("failed to create temp directory")?;

    let (remote_path, remote_filename) = utils::remote_location(
        options.paths.remote,
        options.paths.path_config,
        options.hooks,
    );

    log_debug!("remote_path: {:?}", remote_path);

    let dependencies = crate::hooks::prelude::HookDependencies::production(options.paths.rclone);

    // The hash push stored on the remote lets us skip the download entirely
    // when it already matches the local one.
    if let Some(remote_hash) = utils::marker::remote_metadata(
        dependencies.rclone.as_ref(),
        options.paths.remote,
        &remote_path,
        options.hooks,
    )?
    .and_then(|meta| meta.get(utils::HASH_METADATA_KEY).cloned())
        && utils::force(
            &HookExecType::Pull,
            options.force,
            options.paths.path_config,
            &remote_hash,
        ) == utils::ForceResult::HashMatch
    {
        log_warn!("remote hash matches local content. skipping download");
        return Ok(());
    }

    // `rclone copy` of a directory lands its contents straight in the target,
    // which `find_downloaded` cannot tell from a lone downloaded entry. A named
    // subdirectory keeps a per-file payload unambiguous.
    let download_dir = match (
        utils::files_layout(options.hooks),
        remote_filename.as_deref(),
    ) {
        (true, Some(name)) => {
            let dir = temp_dir.path().join(name);
            std::fs::create_dir_all(&dir).context("failed to create download directory")?;
            dir
        }
        _ => temp_dir.path().to_path_buf(),
    };

    let status = dependencies.rclone.transfer(
        &remote_path,
        download_dir
            .to_str()
            .context("failed to convert download path to str")?,
        &[],
        false,
    )?;

    if !status.success() {
        anyhow::bail!("rclone pull copy failed");
    }

    log_info!("running post-transaction hooks");

    let downloaded_file = utils::find_downloaded(temp_dir.path(), remote_filename.as_deref())?;

    log_debug!(
        "downloaded_file: {:?} (exists: {})",
        downloaded_file,
        downloaded_file.exists()
    );

    // The marker is rcloud's own bookkeeping, not payload: the hooks (a
    // decryption, say) must never see it. Absent on older pushes, hence ignored.
    if utils::files_layout(options.hooks) {
        let _ = std::fs::remove_file(downloaded_file.join(utils::marker::MARKER_FILE));
    }

    utils::check_hooks(options.hooks, &HookExecType::Pull);

    let reversed_hooks: Vec<_> = options.hooks.iter().rev().cloned().collect();
    let context = utils::execute_hooks(
        HookContext::new(
            downloaded_file,
            dependencies.clone(),
            options.paths.remote,
            options.paths.path_config,
        )
        .with_metadata(
            HookContextMetadata::SourceLocalPath,
            &options.paths.path_config.local_path,
        )
        .with_metadata(
            HookContextMetadata::SourceRemotePath,
            &options.paths.path_config.remote_path,
        ),
        &reversed_hooks,
        options.config,
    )?;

    let scan =
        hash::Hash::scan(&context.path).context("failed to calculate processed content hash")?;
    let processed_hash = scan.hash;

    log_debug!("processed hash: {}", processed_hash);

    match utils::force(
        &HookExecType::Pull,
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
            log_info!("local path does not exist, proceding with sync");
        }
    }

    log_info!("moving processed content to local_path");

    utils::clean(
        &HookExecType::Pull,
        options.clean,
        &options.paths.path_config.local_path,
    )?;

    log_debug!(
        "context path: {:?} (exists: {})",
        context.path,
        context.path.exists()
    );

    utils::restore_to(&context.path, &options.paths.path_config.local_path)?;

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
            }
        })
        .context("failed to execute transaction")?;

    utils::manifest::save(&options.paths.path_config.id, &scan.files);

    log_success!(
        "pulled from remote {}:{} -> {}",
        options.paths.remote.remote_name,
        options.paths.path_config.remote_path,
        options.paths.path_config.local_path
    );

    Ok(())
}
