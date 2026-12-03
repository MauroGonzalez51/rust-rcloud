//! Where the remote state of a path lives.
//!
//! A single remote object carries it as object metadata (`rcloud-hash`,
//! `rcloud-user-*`). A per-file payload (Zip layout `Files`) has no single
//! object, and push only refreshes the files it uploads, so any one file may
//! hold stale values. Its state lives instead in one small marker file inside
//! the remote directory, rewritten on every push.
//!
//! The marker holds the very map the object metadata would, so every consumer
//! reads both through [`state`]. This module is the marker file itself plus
//! the same two entry points over a hook list.

use crate::{
    config::prelude::{HookConfig, Remote},
    engine::state,
    hooks::prelude::PayloadShape,
    log_warn,
    ports::RcloneRunner,
};
use anyhow::Context;
use std::{collections::BTreeMap, path::Path};

/// Name of the marker inside the remote directory. Per-file objects always end
/// in `.zst`, so no payload file can collide with it.
pub const MARKER_FILE: &str = ".rcloud.json";

/// Marker key naming what the directory holds (`zip-files`, `zip-pool`).
pub const PAYLOAD_KEY: &str = "rcloud-payload";

/// What the marker `state` says its directory holds, `None` for a marker
/// written before the key existed.
pub fn declared(state: &BTreeMap<String, String>) -> Option<&str> {
    state.get(PAYLOAD_KEY).map(String::as_str)
}

/// Writes the marker into `dir`, the per-file payload about to be uploaded.
pub fn write(dir: &Path, metadata: &BTreeMap<String, String>) -> anyhow::Result<()> {
    std::fs::write(dir.join(MARKER_FILE), serde_json::to_vec(metadata)?)
        .context("failed to write the remote marker")
}

/// Reads the marker of the per-file payload at `location`, `None` when there
/// is none (never pushed, or an older push).
///
/// # Errors
/// Returns an error if rclone cannot be run. An unreadable marker only warns:
/// it must not block a pull.
pub fn read(
    rclone: &dyn RcloneRunner,
    location: &str,
) -> anyhow::Result<Option<BTreeMap<String, String>>> {
    let Some(bytes) = rclone.read_file(&format!("{location}/{MARKER_FILE}"))? else {
        return Ok(None);
    };

    Ok(match serde_json::from_slice(&bytes) {
        Ok(metadata) => Some(metadata),
        Err(err) => {
            log_warn!("ignoring unreadable {MARKER_FILE} on the remote: {err}");
            None
        }
    })
}

/// [`state::stores`] for the shape the `hooks` produce. The binary calls
/// [`state`] directly; this stays for the library API and its tests.
#[allow(dead_code)]
pub fn stores_metadata(remote: &Remote, hooks: &[HookConfig]) -> bool {
    state::stores(remote, &PayloadShape::of(hooks, ""))
}

/// [`state::read`] for the shape the `hooks` produce. The binary calls
/// [`state`] directly; this stays for the library API and its tests.
///
/// # Errors
/// Returns an error if rclone cannot be run.
#[allow(dead_code)]
pub fn remote_metadata(
    rclone: &dyn RcloneRunner,
    remote: &Remote,
    location: &str,
    hooks: &[HookConfig],
) -> anyhow::Result<Option<BTreeMap<String, String>>> {
    state::read(rclone, remote, location, &PayloadShape::of(hooks, ""))
}
