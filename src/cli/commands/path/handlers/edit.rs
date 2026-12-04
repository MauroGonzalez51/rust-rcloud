use crate::prompts::{hooks, path};
use crate::{
    cli::context::CommandContext,
    config::prelude::{PathConfig, PathConfigHooks},
    engine::manifest,
    log_info, log_success, log_warn,
};
use anyhow::Context;
use inquire::Confirm;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub path_id: &'a Option<String>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self { path_id: &None }
    }
}

pub fn describe(hooks: &[crate::config::prelude::HookConfig]) -> String {
    match hooks.is_empty() {
        true => "none".to_string(),
        false => hooks
            .iter()
            .map(|hook| hook.to_string())
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// The Zip layout and shard setting a push pipeline uses, `None` without a Zip
/// hook.
fn zip_setup(
    hooks: &[crate::config::prelude::HookConfig],
) -> Option<(
    crate::hooks::prelude::ZipLayout,
    crate::hooks::prelude::Shards,
)> {
    hooks.iter().find_map(|hook| match hook {
        crate::config::prelude::HookConfig::Zip(zip) => Some((zip.layout, zip.shards)),
        _ => None,
    })
}

/// What changing the Zip layout or the shard count does to the remote copy, or
/// `None` when neither changed.
pub fn layout_warning(current: &PathConfigHooks, updated: &PathConfigHooks) -> Option<String> {
    use crate::hooks::prelude::ZipLayout;

    let (before, after) = (zip_setup(&current.push)?, zip_setup(&updated.push)?);

    match (before, after) {
        (before, after) if before == after => None,
        ((ZipLayout::Pool, _), (ZipLayout::Pool, _)) => Some(
            "the shard count changed: the next push re-uploads every shard and removes the old ones"
                .to_string(),
        ),
        ((old, _), (new, _)) if old != new => Some(format!(
            "the layout changed from {old:?} to {new:?}: the remote directory still holds the \
             old layout, so the next push needs --force and leaves its objects in place"
        )),
        _ => None,
    }
}

/// The path as it should be stored after an edit, or `None` when nothing
/// changed.
///
/// What was last synced no longer describes the new setup once the local path,
/// the remote path or the hooks differ, so the stored hash and remote filename
/// are cleared: the next push is not skipped as "unchanged" and the next pull
/// recomputes the remote name from the hooks.
pub fn edited(
    current: &PathConfig,
    local_path: String,
    remote_path: String,
    hooks: PathConfigHooks,
) -> Option<PathConfig> {
    let hooks_changed =
        serde_json::to_value(&hooks).ok() != serde_json::to_value(&current.hooks).ok();

    if local_path == current.local_path && remote_path == current.remote_path && !hooks_changed {
        return None;
    }

    Some(PathConfig {
        local_path,
        remote_path,
        hooks,
        hash: None,
        remote_filename: None,
        ..current.clone()
    })
}

pub fn path_edit(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    if context.with_registry()?.paths.is_empty() {
        log_warn!("no paths configured");
        return Ok(());
    }

    let path_id = match context.local.path_id {
        Some(value) => value.clone(),
        None => path::Prompt::path_config(
            "Path to edit",
            std::sync::Arc::clone(&context.registry),
            "--id",
        )
        .context("failed to select path config")?,
    };

    let current = context
        .with_registry()?
        .paths
        .iter()
        .find(|p| p.id == path_id)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("path not found"))?;

    let local_input = path::Prompt::path_with("Local path", &current.local_path)
        .prompt()
        .context("failed to get local path")?;

    let Some(local_path) = path::resolve_local_path(&local_input)? else {
        return Ok(());
    };

    let remote_path = path::Prompt::path_with("Remote path", &current.remote_path)
        .with_help_message("path inside the remote, e.g. backups/minecraft")
        .prompt()
        .context("failed to get remote path")?;

    // Only a new remote path has to be free: a registry that already shares a
    // directory must still let the other fields of its paths be edited.
    if remote_path != current.remote_path {
        context.with_registry()?.ensure_free_remote_path(
            &current.remote_id,
            &remote_path,
            Some(&current.id),
        )?;
    }

    let change_hooks = Confirm::new("Change hooks?")
        .with_help_message(&format!(
            "now -> push: {} | pull: {}",
            describe(&current.hooks.push),
            describe(&current.hooks.pull)
        ))
        .with_default(false)
        .prompt()
        .context("failed to get confirmation")?;

    let hooks = match change_hooks {
        true => {
            let (mut push, pull) = hooks::declare_hooks().context("failed to get hooks")?;

            hooks::declare_shards(&mut push, std::path::Path::new(&local_path))
                .context("failed to get shards")?;
            PathConfigHooks { push, pull }
        }
        false => current.hooks.clone(),
    };

    let Some(updated) = edited(&current, local_path, remote_path, hooks) else {
        log_info!("nothing to change");
        return Ok(());
    };

    if updated.local_path != current.local_path {
        log_info!("local:  {} -> {}", current.local_path, updated.local_path);
    }

    if updated.remote_path != current.remote_path {
        log_info!("remote: {} -> {}", current.remote_path, updated.remote_path);
    }

    if describe(&updated.hooks.push) != describe(&current.hooks.push)
        || describe(&updated.hooks.pull) != describe(&current.hooks.pull)
    {
        log_info!(
            "hooks:  push [{}] | pull [{}]",
            describe(&updated.hooks.push),
            describe(&updated.hooks.pull)
        );
    }

    if let Some(warning) = layout_warning(&current.hooks, &updated.hooks) {
        log_warn!("{warning}");
    }

    if current.hash.is_some() {
        log_warn!(
            "the last sync no longer applies: the next push will upload again, and the previous \
             remote copy is left in place (remove it yourself if you no longer need it)"
        );
    }

    let save = Confirm::new("Save changes?")
        .with_default(true)
        .prompt()
        .context("failed to get confirmation")?;

    if !save {
        return Ok(());
    }

    manifest::remove(&context.deps.storage_dir, &updated.id);

    context
        .with_registry()?
        .tx(|rgx| {
            if let Some(path) = rgx.paths.iter_mut().find(|p| p.id == updated.id) {
                *path = updated.clone();
            }
        })
        .context("failed to execute transaction")?;

    log_success!(
        "updated path: {} -> {}",
        updated.local_path,
        updated.remote_path
    );

    Ok(())
}
