//! Where the remote state of a path lives.
//!
//! A single remote object carries it as object metadata (`rcloud-hash`,
//! `rcloud-user-*`). A per-file payload (Zip layout `Files`) has no single
//! object, and push only refreshes the files it uploads, so any one file may
//! hold stale values. Its state lives instead in one small marker file inside
//! the remote directory, rewritten on every push.
//!
//! The marker holds the very map the object metadata would, so every consumer
//! reads both through [`remote_metadata`].

use crate::{
    cli::commands::sync::utils::files_layout,
    config::prelude::{HookConfig, Remote},
    hooks::prelude::RcloneRunner,
    log_warn,
};
use anyhow::Context;
use std::{collections::BTreeMap, path::Path};

/// Name of the marker inside the remote directory. Per-file objects always end
/// in `.zst`, so no payload file can collide with it.
pub const MARKER_FILE: &str = ".rcloud.json";

/// Whether the path can keep rcloud metadata: a per-file payload always can
/// (in the marker), any other needs a backend that stores object metadata.
pub fn stores_metadata(remote: &Remote, hooks: &[HookConfig]) -> bool {
    files_layout(hooks) || remote.supports_metadata()
}

/// Writes the marker into `dir`, the per-file payload about to be uploaded.
pub fn write(dir: &Path, metadata: &BTreeMap<String, String>) -> anyhow::Result<()> {
    std::fs::write(dir.join(MARKER_FILE), serde_json::to_vec(metadata)?)
        .context("failed to write the remote marker")
}

/// The rcloud metadata of the remote copy at `location`, `None` when there is
/// none (never pushed, an older push, or a backend without metadata).
///
/// # Errors
/// Returns an error if rclone cannot be run. An unreadable marker only warns:
/// it must not block a pull.
pub fn remote_metadata(
    rclone: &dyn RcloneRunner,
    remote: &Remote,
    location: &str,
    hooks: &[HookConfig],
) -> anyhow::Result<Option<BTreeMap<String, String>>> {
    if files_layout(hooks) {
        let Some(bytes) = rclone.read_file(&format!("{location}/{MARKER_FILE}"))? else {
            return Ok(None);
        };

        return Ok(match serde_json::from_slice(&bytes) {
            Ok(metadata) => Some(metadata),
            Err(err) => {
                log_warn!("ignoring unreadable {MARKER_FILE} on the remote: {err}");
                None
            }
        });
    }

    match remote.supports_metadata() {
        true => rclone.metadata(location),
        false => Ok(None),
    }
}
