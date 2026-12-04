use crate::prompts::select;
use crate::{
    cli::{
        context::CommandContext,
        output::{self, Cell, Record, Row},
        progress::Progress,
    },
    config::prelude::Remote,
    engine,
    engine::status::PathStatus,
    log_warn,
};
use console::Style;
use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
struct StatusRecord {
    id: String,
    local_path: String,
    remote_path: String,
    /// A `PathStatus` name, or `error` when inspecting the path failed.
    status: &'static str,
    /// `push`, `pull`, or none when no single direction resolves the status.
    action: Option<&'static str>,
    error: Option<String>,
    #[serde(skip)]
    style: Style,
    #[serde(skip)]
    note: &'static str,
}

impl Record for StatusRecord {
    fn row(&self) -> Row {
        let detail = match (&self.error, self.action) {
            (Some(error), _) => error.clone(),
            (None, Some(action)) => action.to_string(),
            (None, None) => self.note.to_string(),
        };

        Row {
            id: self.id.clone(),
            subject: Cell::plain(format!("{} -> {}", self.local_path, self.remote_path)),
            state: Cell::new(self.status.replace('_', " "), self.style.clone()),
            detail: Cell::new(detail, Style::new().dim()),
            ..Row::default()
        }
    }
}

fn record(
    path: &crate::config::prelude::PathConfig,
    state: anyhow::Result<PathStatus>,
) -> StatusRecord {
    let (status, action, error, style, note) = match state {
        Ok(state) => {
            let (style, note) = match state {
                PathStatus::Unchanged => (Style::new().green(), ""),
                PathStatus::LocalChanged | PathStatus::RemoteChanged => (Style::new().yellow(), ""),
                PathStatus::Diverged => (Style::new().red(), "both changed since last sync"),
                PathStatus::NeverSynced | PathStatus::LocalMissing => (Style::new().cyan(), ""),
                PathStatus::RemoteUnknown => (
                    Style::new().dim(),
                    "no remote hash; local matches last sync",
                ),
            };

            (state.as_str(), state.action(), None, style, note)
        }
        Err(err) => ("error", None, Some(err.to_string()), Style::new().red(), ""),
    };

    StatusRecord {
        id: path.id.clone(),
        local_path: path.local_path.clone(),
        remote_path: path.remote_path.clone(),
        status,
        action,
        error,
        style,
        note,
    }
}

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
        return output::print::<StatusRecord>(context.global.output, &[]);
    }

    let rclone = std::sync::Arc::clone(&context.deps.runner);

    // Feature detection may write the registry, so it runs once per remote,
    // before the parallel part.
    let detecting = remotes
        .iter()
        .any(|remote| remote.supported_features.is_empty())
        .then(|| Progress::spinner(context.global.verbose, "Detecting remote features"));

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

    drop(detecting);

    // Hashing is CPU bound and the remote lookups wait on rclone: do every path
    // in parallel. `collect` keeps the input order for printing.
    let checking = Progress::counter(context.global.verbose, paths.len() as u64, "Checking paths");

    let states: Vec<anyhow::Result<PathStatus>> = paths
        .par_iter()
        .map(|path| {
            let state = match remotes.iter().find(|r| r.id == path.remote_id) {
                None => Err(anyhow::anyhow!("remote does not exist")),
                Some(remote) => engine::status::inspect(rclone.as_ref(), path, remote),
            };

            checking.inc();
            state
        })
        .collect();

    // Gone before the output, so it starts on a clean line.
    drop(checking);

    let records: Vec<StatusRecord> = paths
        .iter()
        .zip(states)
        .map(|(path, state)| record(path, state))
        .collect();

    output::print(context.global.output, &records)
}
