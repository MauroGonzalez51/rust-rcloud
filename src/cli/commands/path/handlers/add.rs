use crate::{
    cli::{
        commands::path::utils::{hooks, path, tags},
        context::CommandContext,
    },
    config::prelude::*,
    log_debug, log_success, log_warn, utils,
};
use anyhow::Context;
use inquire::Confirm;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub remote_id: &'a Option<String>,
    pub local_path: &'a Option<String>,
    pub remote_path: &'a Option<String>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            remote_id: &None,
            local_path: &None,
            remote_path: &None,
        }
    }
}

pub fn path_add(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    if context.with_registry()?.remotes.is_empty() {
        log_warn!("there are no remotes configured");
        return Ok(());
    }

    let remote_id = match context.local.remote_id {
        Some(value) => value,
        None => &path::Prompt::remote_id::<
            fn(inquire::Select<'_, String>) -> inquire::Select<'_, String>,
        >(std::sync::Arc::clone(&context.registry), None)
        .context("failed to get remote_id")?,
    };

    let local_path = match context.local.local_path {
        Some(value) => value,
        None => &path::Prompt::path("Local path")
            .prompt()
            .context("failed to get local path")?,
    };

    let local_path = match utils::expand_path(local_path) {
        Ok(path) => path,
        Err(_) => {
            let expanded = shellexpand::tilde(local_path).to_string();

            let create = Confirm::new("Local path does not exist. Create it?")
                .with_default(true)
                .prompt()
                .context("failed to get confirmation")?;

            if !create {
                return Ok(());
            }

            let path = std::path::Path::new(&expanded);

            let is_file =
                path.extension().is_some() && !expanded.ends_with('/') && !expanded.ends_with('\\');

            if is_file {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).with_context(|| {
                        format!(
                            "failed to create parent directory for file: {}",
                            path.display()
                        )
                    })?;
                }

                std::fs::File::create(path)
                    .with_context(|| format!("failed to create file: {}", path.display()))?;
            } else {
                std::fs::create_dir_all(path)
                    .with_context(|| format!("failed to create directory: {}", path.display()))?;
            }

            utils::expand_path(local_path).with_context(|| {
                format!(
                    "failed to expand local path after creating it: {:?}",
                    local_path
                )
            })?
        }
    };

    let local_path = local_path.to_string_lossy().to_string();

    let remote_path = match context.local.remote_path {
        Some(value) => value,
        None => &path::Prompt::path("Remote path")
            .with_help_message("path inside the remote, e.g. backups/minecraft")
            .prompt()
            .context("failed to get remote path")?,
    };

    log_debug!(
        "{} -> (remote_id: {}):{}",
        local_path,
        remote_id,
        remote_path
    );

    let (push, pull) = hooks::declare_hooks().context("failed to get hooks")?;

    let tags = tags::declare_tags(std::sync::Arc::clone(&context.registry))
        .context("failed to get tags")?;

    let path_config = PathConfig {
        id: uuid::Uuid::new_v4().to_string(),
        remote_id: remote_id.clone(),
        local_path: local_path.clone(),
        remote_path: remote_path.clone(),
        hash: None,
        remote_filename: None,
        hooks: PathConfigHooks { push, pull },
        tags,
    };

    log_debug!("using path_config: {:?}", path_config);

    let summary = format!(
        "{} -> {} (push hooks: {}, pull hooks: {}, tags: {})",
        path_config.local_path,
        path_config.remote_path,
        path_config.hooks.push.len(),
        path_config.hooks.pull.len(),
        match path_config.tags.is_empty() {
            true => "none".to_string(),
            false => path_config.tags.join(", "),
        }
    );

    context
        .with_registry()?
        .tx(|rgx| rgx.paths.push(path_config))
        .context("failed to execute transaction")?;

    log_success!("added path: {}", summary);

    Ok(())
}
