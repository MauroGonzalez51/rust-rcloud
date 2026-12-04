use crate::prompts::select;
use crate::{
    cli::{commands::sync::handlers::single, context::CommandContext},
    log_error, log_info, log_success, log_warn,
};
use anyhow::Context;
use std::io::IsTerminal;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub tags: &'a [String],
    pub path_ids: &'a [String],
    pub force: &'a Option<bool>,
    pub clean: &'a Option<bool>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            tags: &[],
            path_ids: &[],
            force: &None,
            clean: &None,
        }
    }
}

pub fn sync_all(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    // The direction of each path is asked on stderr: without a terminal the
    // batch would die halfway, so refuse before syncing anything.
    if !std::io::stderr().is_terminal() {
        anyhow::bail!(
            "syncing several paths asks the direction of each one and needs a terminal; \
             to sync unattended use `rcloud sync path <ID> --direction <DIRECTION>`"
        );
    }

    let matching_paths_ids = select::resolve_paths(
        &*context.with_registry()?,
        context.local.path_ids,
        context.local.tags,
        "Paths to sync",
    )?;

    log_success!("found {} path(s) to sync", matching_paths_ids.len());

    if matching_paths_ids.is_empty() {
        return Ok(());
    }

    run_batch(
        matching_paths_ids,
        |path_id| {
            let Some((local_path, remote_path)) = context
                .with_registry()?
                .paths
                .iter()
                .find(|p| p.id == path_id)
                .map(|p| (p.local_path.clone(), p.remote_path.clone()))
            else {
                return Ok(());
            };

            log_success!("Sync path: {} -> {}", local_path, remote_path);

            single::sync_single(context.with_args(single::LocalArgs {
                direction: &None,
                path_id: &Some(path_id.to_owned()),
                force: context.local.force,
                clean: context.local.clean,
                metadata: &None,
            }))
            .with_context(|| format!("syncing {local_path} -> {remote_path}"))?;

            log_info!("synced {} -> {}", local_path, remote_path);

            Ok(())
        },
        || {
            inquire::Confirm::new("Continue with the remaining paths?")
                .with_default(true)
                .prompt()
                .context("failed to get confirmation")
        },
    )
}

/// Syncs each id with `sync_one`. After a failure asks `confirm` whether to go
/// on. Fails when any path failed, also when the batch was cut short.
fn run_batch(
    path_ids: Vec<String>,
    mut sync_one: impl FnMut(&str) -> anyhow::Result<()>,
    mut confirm: impl FnMut() -> anyhow::Result<bool>,
) -> anyhow::Result<()> {
    let mut failed = 0usize;

    for path_id in path_ids {
        if let Err(err) = sync_one(&path_id) {
            failed += 1;

            log_error!("an error ocurred while {:#}", err);

            if !confirm()? {
                log_warn!("sync aborted by user");
                break;
            }
        }
    }

    if failed > 0 {
        anyhow::bail!("{failed} path(s) failed to sync");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| i.to_string()).collect()
    }

    #[test]
    fn all_succeeding_is_ok() {
        assert!(run_batch(ids(3), |_| Ok(()), || panic!("no failure to confirm")).is_ok());
    }

    #[test]
    fn a_failure_counts_and_the_others_still_run() {
        let mut synced = Vec::new();

        let err = run_batch(
            ids(3),
            |id| {
                if id == "1" {
                    anyhow::bail!("boom");
                }
                synced.push(id.to_owned());
                Ok(())
            },
            || Ok(true),
        )
        .unwrap_err();

        assert_eq!(synced, ["0", "2"]);
        assert_eq!(err.to_string(), "1 path(s) failed to sync");
    }

    #[test]
    fn declining_to_continue_still_fails() {
        let mut attempted = 0;

        let err = run_batch(
            ids(3),
            |_| {
                attempted += 1;
                anyhow::bail!("boom")
            },
            || Ok(false),
        )
        .unwrap_err();

        assert_eq!(attempted, 1);
        assert_eq!(err.to_string(), "1 path(s) failed to sync");
    }
}
