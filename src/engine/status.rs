//! What a path needs: comparing the local hash, the hash stored in the registry
//! (last sync) and the hash on the remote. Data only: how it is shown is up to
//! the caller.

use crate::{
    config::prelude::{PathConfig, Remote},
    ports::RcloneRunner,
    utils::hash::Hash,
};

/// What a path needs, from comparing the local hash, the hash stored in the
/// registry (last sync) and the hash on the remote object.
#[derive(Debug, PartialEq, Eq)]
pub enum PathStatus {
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

impl PathStatus {
    /// Stable name of the status, as `sync status --output json` reports it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::LocalChanged => "local_changed",
            Self::RemoteChanged => "remote_changed",
            Self::Diverged => "diverged",
            Self::NeverSynced => "never_synced",
            Self::LocalMissing => "local_missing",
            Self::RemoteUnknown => "remote_unknown",
        }
    }

    /// The sync direction that resolves the status, when there is exactly one.
    pub fn action(&self) -> Option<&'static str> {
        match self {
            Self::LocalChanged | Self::NeverSynced => Some("push"),
            Self::RemoteChanged | Self::LocalMissing => Some("pull"),
            Self::Unchanged | Self::Diverged | Self::RemoteUnknown => None,
        }
    }
}

pub fn classify(
    local: Option<&str>,
    stored: Option<&str>,
    remote: Option<&str>,
    remote_known: bool,
) -> PathStatus {
    let Some(local) = local else {
        return PathStatus::LocalMissing;
    };

    let Some(stored) = stored else {
        return PathStatus::NeverSynced;
    };

    match (local != stored, remote.map(|r| r != stored)) {
        (true, Some(true)) => PathStatus::Diverged,
        (true, _) => PathStatus::LocalChanged,
        (false, Some(true)) => PathStatus::RemoteChanged,
        (false, None) if !remote_known => PathStatus::RemoteUnknown,
        (false, _) => PathStatus::Unchanged,
    }
}

pub fn inspect(
    rclone: &dyn RcloneRunner,
    path: &PathConfig,
    remote: &Remote,
) -> anyhow::Result<PathStatus> {
    let local_path = std::path::PathBuf::from(&path.local_path);

    let local = match local_path.exists() {
        true => Some(Hash::hash_path(&local_path)?),
        false => None,
    };

    let shape = super::location::recorded_shape(path, &path.hooks.pull);
    let location = super::RemoteLocation::of(remote, path, &shape).location;

    let remote_hash = super::state::read(rclone, remote, &location, &shape)?
        .and_then(|meta| meta.get(super::HASH_METADATA_KEY).cloned());

    Ok(classify(
        local.as_deref(),
        path.hash.as_deref(),
        remote_hash.as_deref(),
        remote_hash.is_some(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_states() {
        assert_eq!(
            classify(None, Some("a"), Some("a"), true),
            PathStatus::LocalMissing
        );
        assert_eq!(
            classify(Some("a"), None, None, false),
            PathStatus::NeverSynced
        );
        assert_eq!(
            classify(Some("b"), Some("a"), Some("a"), true),
            PathStatus::LocalChanged
        );
        assert_eq!(
            classify(Some("a"), Some("a"), Some("c"), true),
            PathStatus::RemoteChanged
        );
        assert_eq!(
            classify(Some("b"), Some("a"), Some("c"), true),
            PathStatus::Diverged
        );
        assert_eq!(
            classify(Some("a"), Some("a"), Some("a"), true),
            PathStatus::Unchanged
        );
        assert_eq!(
            classify(Some("a"), Some("a"), None, false),
            PathStatus::RemoteUnknown
        );
    }
}
