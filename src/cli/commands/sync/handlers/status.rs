use crate::{
    cli::{
        commands::{remote::utils::remote, sync::utils},
        context::CommandContext,
    },
    config::prelude::{PathConfig, Remote},
    hooks::prelude::{HookDependencies, RcloneRunner},
    log_warn,
    utils::hash,
};
use console::Style;

#[derive(Clone, Default)]
pub struct LocalArgs<'a> {
    pub path_ids: &'a [String],
    pub tags: &'a [String],
}

/// What a path needs, from comparing the local hash, the hash stored in the
/// registry (last sync) and the hash on the remote object.
#[derive(Debug, PartialEq)]
enum State {
    Unchanged,
    /// Local content differs from the last sync: push.
    LocalChanged,
    /// Remote hash differs from the last sync: pull.
    RemoteChanged,
    /// Both differ from the last sync.
    Diverged,
    NeverSynced,
    LocalMissing,
    /// No remote hash (object missing, or the backend stores no metadata).
    RemoteUnknown,
}

fn classify(
    local: Option<&str>,
    stored: Option<&str>,
    remote: Option<&str>,
    remote_known: bool,
) -> State {
    let Some(local) = local else {
        return State::LocalMissing;
    };

    let Some(stored) = stored else {
        return State::NeverSynced;
    };

    match (local != stored, remote.map(|r| r != stored)) {
        (true, Some(true)) => State::Diverged,
        (true, _) => State::LocalChanged,
        (false, Some(true)) => State::RemoteChanged,
        (false, None) if !remote_known => State::RemoteUnknown,
        (false, _) => State::Unchanged,
    }
}

fn inspect(
    context: &CommandContext<LocalArgs>,
    rclone: &dyn RcloneRunner,
    path: &PathConfig,
    remote: Remote,
) -> anyhow::Result<State> {
    let local_path = std::path::PathBuf::from(&path.local_path);

    let local = match local_path.exists() {
        true => Some(hash::Hash::hash_path(&local_path)?),
        false => None,
    };

    let remote =
        remote::Utils::ensure_features(std::sync::Arc::clone(&context.registry), rclone, remote);

    let remote_hash = match remote.supports_metadata() {
        true => {
            let (location, _) = utils::remote_location(&remote, path, &path.hooks.pull);

            rclone
                .metadata(&location)?
                .and_then(|meta| meta.get(utils::HASH_METADATA_KEY).cloned())
        }
        false => None,
    };

    Ok(classify(
        local.as_deref(),
        path.hash.as_deref(),
        remote_hash.as_deref(),
        remote_hash.is_some(),
    ))
}

pub fn sync_status(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    let (paths, remotes) = {
        let registry = context.with_registry()?;

        let ids = utils::resolve_paths(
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

    let rclone = HookDependencies::production(&context.global.rclone).rclone;

    for path in &paths {
        let (label, style, hint) = match remotes.iter().find(|r| r.id == path.remote_id) {
            None => (
                "error",
                Style::new().red(),
                "remote does not exist".to_string(),
            ),
            Some(remote) => match inspect(&context, rclone.as_ref(), path, remote.clone()) {
                Ok(State::Unchanged) => ("unchanged", Style::new().green(), String::new()),
                Ok(State::LocalChanged) => ("local changed", Style::new().yellow(), "push".into()),
                Ok(State::RemoteChanged) => {
                    ("remote changed", Style::new().yellow(), "pull".into())
                }
                Ok(State::Diverged) => (
                    "diverged",
                    Style::new().red(),
                    "both changed since last sync".into(),
                ),
                Ok(State::NeverSynced) => ("never synced", Style::new().cyan(), "push".into()),
                Ok(State::LocalMissing) => ("local missing", Style::new().cyan(), "pull".into()),
                Ok(State::RemoteUnknown) => (
                    "remote unknown",
                    Style::new().dim(),
                    "no remote hash; local matches last sync".into(),
                ),
                Err(err) => ("error", Style::new().red(), err.to_string()),
            },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_states() {
        assert_eq!(
            classify(None, Some("a"), Some("a"), true),
            State::LocalMissing
        );
        assert_eq!(classify(Some("a"), None, None, false), State::NeverSynced);
        assert_eq!(
            classify(Some("b"), Some("a"), Some("a"), true),
            State::LocalChanged
        );
        assert_eq!(
            classify(Some("a"), Some("a"), Some("c"), true),
            State::RemoteChanged
        );
        assert_eq!(
            classify(Some("b"), Some("a"), Some("c"), true),
            State::Diverged
        );
        assert_eq!(
            classify(Some("a"), Some("a"), Some("a"), true),
            State::Unchanged
        );
        assert_eq!(
            classify(Some("a"), Some("a"), None, false),
            State::RemoteUnknown
        );
    }
}
