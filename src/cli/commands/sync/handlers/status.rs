use crate::prompts::select;
use crate::{
    cli::context::CommandContext, config::prelude::Remote, engine, engine::status::PathStatus,
    log_warn,
};
use console::Style;
use rayon::prelude::*;

#[derive(Clone, Default)]
pub struct LocalArgs<'a> {
    pub path_ids: &'a [String],
    pub tags: &'a [String],
}

pub fn sync_status(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    let (paths, remotes) = {
        let registry = context.with_registry()?;

        let ids = select::resolve_paths(
            &registry,
            context.local.path_ids,
            context.local.tags,
            "Paths to check",
        )?;

        (
            registry
                .paths
                .iter()
                .filter(|p| ids.contains(&p.id))
                .cloned()
                .collect::<Vec<_>>(),
            registry.remotes.clone(),
        )
    };

    if paths.is_empty() {
        log_warn!("no paths to check");
        return Ok(());
    }

    let rclone = std::sync::Arc::clone(&context.deps.runner);

    // Feature detection may write the registry, so it runs once per remote,
    // before the parallel part.
    let remotes: Vec<Remote> = remotes
        .into_iter()
        .map(|remote| {
            engine::remote::Utils::ensure_features(
                std::sync::Arc::clone(&context.registry),
                rclone.as_ref(),
                remote,
            )
        })
        .collect();

    // Hashing is CPU bound and the remote lookups wait on rclone: do every path
    // in parallel. `collect` keeps the input order for printing.
    let states: Vec<anyhow::Result<PathStatus>> = paths
        .par_iter()
        .map(
            |path| match remotes.iter().find(|r| r.id == path.remote_id) {
                None => Err(anyhow::anyhow!("remote does not exist")),
                Some(remote) => engine::status::inspect(rclone.as_ref(), path, remote),
            },
        )
        .collect();

    for (path, state) in paths.iter().zip(states) {
        let (label, style, hint) = match state {
            Ok(PathStatus::Unchanged) => ("unchanged", Style::new().green(), String::new()),
            Ok(PathStatus::LocalChanged) => ("local changed", Style::new().yellow(), "push".into()),
            Ok(PathStatus::RemoteChanged) => {
                ("remote changed", Style::new().yellow(), "pull".into())
            }
            Ok(PathStatus::Diverged) => (
                "diverged",
                Style::new().red(),
                "both changed since last sync".into(),
            ),
            Ok(PathStatus::NeverSynced) => ("never synced", Style::new().cyan(), "push".into()),
            Ok(PathStatus::LocalMissing) => ("local missing", Style::new().cyan(), "pull".into()),
            Ok(PathStatus::RemoteUnknown) => (
                "remote unknown",
                Style::new().dim(),
                "no remote hash; local matches last sync".into(),
            ),
            Err(err) => ("error", Style::new().red(), err.to_string()),
        };

        println!(
            "{:<15} {} -> {}  {}",
            style.apply_to(label),
            path.local_path,
            path.remote_path,
            Style::new()
                .dim()
                .apply_to(format!("[{}] {}", path.id, hint))
        );
    }

    Ok(())
}
