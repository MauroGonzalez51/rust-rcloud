use crate::{
    config::prelude::{AppConfig, HookConfig, HookExecType, PathConfig, Registry, Remote},
    engine,
    hooks::prelude::{HookContext, HookContextMetadata, PushTarget, SourceFiles, StateLocation},
    log_debug, log_info, log_success, log_warn,
};
use anyhow::Context;
use std::path::PathBuf;

/// Path-related inputs for a push.
pub struct PushOptionsPaths<'a> {
    /// Target remote.
    pub remote: &'a Remote,
    /// Path configuration being pushed.
    pub path_config: &'a PathConfig,
}

/// Inputs for [`push`].
pub struct PushOptions<'a> {
    /// Application configuration.
    pub config: &'a AppConfig,
    /// Runner, password provider, metadata resolver and state directory.
    pub deps: &'a engine::EngineDeps,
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
/// 2. Unless `force`, refuse to overwrite remote content this machine never
///    pulled: a diverged remote, or one never pulled here, fails; a backend
///    without metadata asks for confirmation.
/// 3. Run the push hooks in order over a [`HookContext`], transforming the
///    content (compress, encrypt, back up, ...).
/// 4. Rename the processed output to the hook-adjusted remote filename
///    (see [`compute_remote_filename`](crate::engine::compute_remote_filename())).
/// 5. Upload via `rclone` and, on success, persist the new hash in the registry.
///
/// # Errors
/// Returns an error if hashing, a hook, the rename, or the rclone upload fails.
pub fn push(options: PushOptions) -> anyhow::Result<()> {
    log_info!("running pre-transaction hooks");

    let scan =
        crate::utils::hash::Hash::scan(std::path::Path::new(&options.paths.path_config.local_path))
            .context("failed to calculate content hash")?;
    let processed_hash = scan.hash;

    log_debug!("calculated hash: {}", processed_hash);

    match engine::force(
        &HookExecType::Push,
        options.force,
        options.paths.path_config,
        &processed_hash,
    ) {
        engine::ForceResult::Proceed => {}
        engine::ForceResult::HashMatch => {
            log_warn!("content unchanged (hash match). skipping");
            return Ok(());
        }
        engine::ForceResult::PathNotFound => {
            unreachable!();
        }
    }

    engine::check_hooks(options.hooks, &HookExecType::Push);

    // Loaded before the upload: it is what the remote mirrors right now.
    let previous_files =
        engine::manifest::load(&options.deps.storage_dir, &options.paths.path_config.id);

    // An old registry may still hold paths that share a remote directory.
    // They overwrite each other, so say so, once per push.
    if let Some(other) = options
        .registry
        .lock()
        .map_err(|e| anyhow::anyhow!("{}", e))?
        .overlapping(
            &options.paths.path_config.remote_id,
            &options.paths.path_config.remote_path,
            Some(&options.paths.path_config.id),
        )
    {
        log_warn!(
            "remote path '{}' overlaps with path {} ({}): they share a remote directory and \
             overwrite each other",
            options.paths.path_config.remote_path,
            other.id,
            other.remote_path
        );
    }

    let shape =
        engine::location::pushed_shape(options.hooks, &options.paths.path_config.remote_path);

    let stores_metadata = engine::state::stores(options.paths.remote, &shape);

    let dependencies = options.deps.hooks();

    let remote_dest =
        engine::RemoteLocation::of(options.paths.remote, options.paths.path_config, &shape)
            .location;

    // What the remote directory says about itself: whether it holds another
    // layout, and, for a hook that plans from it, what the last push left.
    let remote_state = match shape.payload {
        Some(_) => engine::state::read(
            dependencies.rclone.as_ref(),
            options.paths.remote,
            &remote_dest,
            &shape,
        )?,
        None => None,
    };

    // Uploading over a directory that holds another layout would mix the two.
    // `--force` goes ahead; only what rcloud recorded is ever deleted.
    if !*options.force {
        engine::state::ensure_payload(&shape, remote_state.as_ref()).map_err(|err| {
            anyhow::anyhow!("{err}. purge that remote directory or push with --force")
        })?;
    }

    let dependencies = options.deps.hooks();

    if !stores_metadata && options.metadata.is_some_and(|entries| !entries.is_empty()) {
        anyhow::bail!(
            "remote '{}' does not store metadata, cannot use --metadata",
            options.paths.remote.remote_name
        );
    }

    // What the last push recorded on the remote: the hash the overwrite guard
    // compares, and the user metadata to reconcile.
    let recorded = engine::location::recorded_shape(options.paths.path_config, options.hooks);
    let remote_metadata = match stores_metadata {
        true => {
            let _progress = options
                .deps
                .progress
                .as_ref()
                .map(|progress| progress.spinner("Reading remote metadata"));

            engine::state::read(
                dependencies.rclone.as_ref(),
                options.paths.remote,
                &engine::RemoteLocation::of(
                    options.paths.remote,
                    options.paths.path_config,
                    &recorded,
                )
                .location,
                &recorded,
            )?
            .unwrap_or_default()
        }
        false => Default::default(),
    };

    if !*options.force {
        guard_overwrite(
            options.deps.confirm.as_ref(),
            stores_metadata,
            options.paths.path_config.hash.as_deref(),
            &processed_hash,
            remote_metadata
                .get(engine::HASH_METADATA_KEY)
                .map(String::as_str),
        )?;
    }

    let reconciled;
    let extra_metadata: &[(String, String)] = match stores_metadata {
        true => {
            reconciled = options
                .deps
                .metadata
                .resolve(&remote_metadata, options.metadata)?;
            &reconciled
        }
        false => {
            log_info!(
                "remote '{}' does not store metadata. pull will not be able to skip downloads",
                options.paths.remote.remote_name
            );
            &[]
        }
    };

    let context = engine::execute_hooks(
        HookContext::new(
            PathBuf::from(&options.paths.path_config.local_path),
            dependencies.clone(),
            options.paths.remote,
            options.paths.path_config,
        )
        .with_metadata(HookContextMetadata::CalculatedHash, &processed_hash)
        .with_source(SourceFiles {
            current: scan.files.clone(),
            previous: previous_files.clone(),
        })
        .with_target(PushTarget {
            location: remote_dest.clone(),
            shape: shape.clone(),
            state: remote_state,
            force: *options.force,
        }),
        options.hooks,
        options.config,
    )?;

    let final_name = shape.name.clone();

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

            engine::rename_within(&context.path, &renamed_path)?;

            renamed_path
        }
    };

    log_debug!("final_path: {:?}", final_path);

    let prefixed: Vec<(String, &str)> = extra_metadata
        .iter()
        .map(|(k, v)| (format!("{}{}", engine::USER_METADATA_PREFIX, k), v.as_str()))
        .collect();

    let metadata: Vec<(&str, &str)> = match stores_metadata {
        true => std::iter::once((engine::HASH_METADATA_KEY, processed_hash.as_str()))
            .chain(prefixed.iter().map(|(k, v)| (k.as_str(), *v)))
            .collect(),
        false => Vec::new(),
    };

    // A tree keeps its state in the marker, not on every object, so forcing
    // never has to rewrite identical files for it to land.
    let in_marker = shape.state() == StateLocation::Marker;
    match &context.outcome {
        // The hook decided what to upload and what to delete: objects first, the
        // marker last. The manifest-based mirror below does not apply to it.
        Some(outcome) => engine::upload_in_phases(
            dependencies.rclone.as_ref(),
            &final_path,
            &remote_dest,
            &shape,
            &metadata,
            outcome,
        )?,
        None => {
            let metadata = engine::state::attach(&shape, &final_path, metadata)?;

            let status = dependencies.rclone.transfer(
                final_path
                    .to_str()
                    .context("failed to convert final_path to str")?,
                &remote_dest,
                &metadata,
                *options.force && !in_marker,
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
                let suffix = shape.object_suffix();

                let uploaded: std::collections::BTreeSet<String> =
                    walkdir::WalkDir::new(&final_path)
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

                for file in engine::manifest::removed(previous, &uploaded) {
                    log_info!("removing from remote: {}{}", file, suffix);
                    dependencies
                        .rclone
                        .delete_file(&format!("{}/{}{}", remote_dest, file, suffix))?;
                }
            }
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

    engine::manifest::save(
        &options.deps.storage_dir,
        &options.paths.path_config.id,
        &scan.files,
    );

    log_success!(
        "sent to remote {} -> {}",
        options.paths.path_config.local_path,
        remote_dest
    );

    Ok(())
}

/// Refuses a push that would overwrite remote content this machine never
/// pulled. `stored` is the hash of the last sync, `local` the content about to
/// go up, `remote` the hash the remote holds (`None` when it holds none).
///
/// - Remote hash equal to the local one, or no remote copy: nothing to lose.
/// - No stored hash but a different remote one: pull first.
/// - Remote hash unlike the stored one: both sides changed (diverged).
/// - A backend without metadata cannot tell: the user decides.
///
/// # Errors
/// Returns an error when the push must not go ahead, or when asking fails.
fn guard_overwrite(
    confirm: &dyn crate::ports::Confirmer,
    stores_metadata: bool,
    stored: Option<&str>,
    local: &str,
    remote: Option<&str>,
) -> anyhow::Result<()> {
    if !stores_metadata {
        log_warn!("remote stores no hash: cannot tell whether this push overwrites newer content");

        if !confirm.confirm("Push anyway?")? {
            anyhow::bail!("push cancelled");
        }

        return Ok(());
    }

    let Some(remote) = remote else {
        return Ok(());
    };

    if remote == local {
        return Ok(());
    }

    match stored {
        None => anyhow::bail!(
            "remote holds content this machine never pulled: pull first or push with --force"
        ),
        Some(stored) if stored != remote => anyhow::bail!(
            "remote changed since the last sync (diverged): pull first or push with --force"
        ),
        Some(_) => Ok(()),
    }
}
