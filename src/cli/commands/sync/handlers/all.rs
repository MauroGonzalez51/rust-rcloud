use crate::{
    cli::{
        commands::{
            path::utils::tags,
            sync::{handlers::single, utils},
        },
        context::CommandContext,
    },
    config::prelude::HookExecType,
    log_error, log_info, log_success, log_warn,
};
use anyhow::Context;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub tags: &'a [String],
    pub direction: &'a Option<HookExecType>,
    pub force: &'a Option<bool>,
    pub clean: &'a Option<bool>,
    pub metadata: &'a [(String, String)],
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            tags: &[],
            direction: &None,
            force: &None,
            clean: &None,
            metadata: &[],
        }
    }
}

pub fn sync_all(mut context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    let tags = match context.local.tags.is_empty() {
        true => tags::select_tags(std::sync::Arc::clone(&context.registry))?,
        false => context.local.tags.to_vec(),
    };

    let matching_paths_ids: Vec<String> = match tags.is_empty() {
        true => context
            .with_registry()?
            .paths
            .iter()
            .map(|p| p.id.clone())
            .collect(),
        false => context
            .with_registry()?
            .paths
            .iter()
            .filter(|p| p.tags.iter().any(|t| tags.contains(t)))
            .map(|p| p.id.clone())
            .collect(),
    };

    log_success!("found {} path(s) to sync", matching_paths_ids.len());

    if matching_paths_ids.is_empty() {
        return Ok(());
    }

    let direction = match context.local.direction {
        Some(value) => *value,
        None => inquire::Select::new(
            "Direction (for all paths)",
            vec![HookExecType::Push, HookExecType::Pull],
        )
        .with_vim_mode(true)
        .prompt()
        .context("failed to select direction")?,
    };

    utils::ensure_unique(context.local.metadata)?;
    let metadata = Some(context.local.metadata.to_vec());

    for path_id in matching_paths_ids {
        let path_info = context
            .with_registry()?
            .paths
            .iter()
            .find(|p| p.id == path_id)
            .map(|p| (p.local_path.clone(), p.remote_path.clone()));

        if let Some((local_path, remote_path)) = path_info {
            log_success!("Sync path: {} -> {}", local_path, remote_path);

            let args = single::LocalArgs {
                direction: &Some(direction),
                path_id: &Some(path_id),
                force: context.local.force,
                clean: context.local.clean,
                metadata: &metadata,
            };

            let path_context = context.with_args(args);

            match single::sync_single(path_context) {
                Ok(_context) => {
                    context.registry = _context.registry;
                    log_info!("synced {} -> {}", local_path, remote_path);
                }
                Err(err) => {
                    log_error!(
                        "an error ocurred while syncing {} -> {}: {}",
                        local_path,
                        remote_path,
                        err
                    );

                    let should_continue =
                        inquire::Confirm::new("Continue with the remaining paths?")
                            .with_default(true)
                            .prompt()
                            .context("failed to get confirmation")?;

                    if !should_continue {
                        log_warn!("sync aborted by user");
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}
