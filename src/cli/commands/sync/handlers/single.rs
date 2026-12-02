use crate::{
    cli::{
        commands::{path::utils::path, remote::utils::remote, sync::utils},
        context::CommandContext,
    },
    config::prelude::HookExecType,
    hooks::prelude::HookDependencies,
    log_info, log_warn,
};

use anyhow::Context;

#[derive(Clone, Debug)]
pub struct LocalArgs<'a> {
    pub direction: &'a Option<HookExecType>,
    pub path_id: &'a Option<String>,
    pub force: &'a Option<bool>,
    pub clean: &'a Option<bool>,
    /// Metadata to attach on push. `None` asks interactively; `Some` is used
    /// as given (even when empty).
    pub metadata: &'a Option<Vec<(String, String)>>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            direction: &None,
            path_id: &None,
            force: &None,
            clean: &None,
            metadata: &None,
        }
    }
}

struct DirectionOption(HookExecType);

impl std::fmt::Display for DirectionOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            HookExecType::Push => write!(f, "Push (local -> remote)"),
            HookExecType::Pull => write!(f, "Pull (remote -> local)"),
        }
    }
}

pub fn sync_single(
    context: CommandContext<LocalArgs>,
) -> anyhow::Result<CommandContext<LocalArgs>> {
    let path_id = match context.local.path_id {
        Some(value) => value.clone(),
        None => path::Prompt::path_config("Path", std::sync::Arc::clone(&context.registry))
            .context("failed to select path")?
            .clone(),
    };

    let direction = match context.local.direction {
        Some(value) => *value,
        None => {
            inquire::Select::new(
                "Direction",
                vec![
                    DirectionOption(HookExecType::Push),
                    DirectionOption(HookExecType::Pull),
                ],
            )
            .with_vim_mode(true)
            .prompt()
            .context("failed to select direction")?
            .0
        }
    };

    let path_config = context
        .with_registry()?
        .paths
        .iter()
        .find(|p| p.id == path_id)
        .ok_or_else(|| anyhow::anyhow!("path does not exists"))?
        .clone();

    let remote_config = context
        .with_registry()?
        .remotes
        .iter()
        .find(|r| r.id == path_config.remote_id)
        .ok_or_else(|| anyhow::anyhow!("remote does not exists"))?
        .clone();

    let remote_config = remote::Utils::ensure_features(
        std::sync::Arc::clone(&context.registry),
        HookDependencies::production(&context.global.rclone)
            .rclone
            .as_ref(),
        remote_config,
    );

    let hooks = &path_config.hooks;

    let force = context.local.force.unwrap_or(false);
    let clean = context.local.clean.unwrap_or(false);

    if force {
        log_warn!("using force option");
    }

    if clean && matches!(direction, HookExecType::Pull) {
        log_info!(
            "local directory {} will be cleaned before pulling",
            path_config.local_path
        );
    }

    if matches!(direction, HookExecType::Pull)
        && context
            .local
            .metadata
            .as_ref()
            .is_some_and(|entries| !entries.is_empty())
    {
        log_warn!("--metadata is only used on push. ignoring");
    }

    match direction {
        HookExecType::Push => {
            if let Some(entries) = context.local.metadata {
                utils::ensure_unique(entries)?;
            }

            utils::push(utils::push::PushOptions {
                config: &context.config,
                registry: std::sync::Arc::clone(&context.registry),
                paths: utils::push::PushOptionsPaths {
                    rclone: &context.global.rclone,
                    remote: &remote_config,
                    path_config: &path_config,
                },
                hooks: &hooks.push,
                force: &force,
                metadata: context.local.metadata.as_deref(),
            })?
        }

        HookExecType::Pull => utils::pull(utils::pull::PullOptions {
            config: &context.config,
            registry: std::sync::Arc::clone(&context.registry),
            paths: utils::pull::PullOptionsPaths {
                rclone: &context.global.rclone,
                remote: &remote_config,
                path_config: &path_config,
            },
            hooks: &hooks.pull,
            clean: &clean,
            force: &force,
        })?,
    }

    Ok(context)
}
