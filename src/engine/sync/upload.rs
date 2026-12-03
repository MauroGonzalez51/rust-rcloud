//! Uploading a payload whose hook reported a [`PayloadOutcome`].
//!
//! The state on the remote (the marker) tells the next push what the remote
//! holds, so it must never run ahead of the data: the objects go first, then
//! the deletions, and the marker last. A push that stops half way leaves the
//! previous marker, and the next push redoes the missing part.

use crate::{
    engine::{marker, state},
    hooks::prelude::{PayloadOutcome, PayloadShape},
    log_info,
    ports::RcloneRunner,
};
use anyhow::Context;
use std::path::Path;

/// Uploads `payload` (the objects the hook built) to `destination`, deletes
/// `outcome.remove` from there, then uploads the marker holding `entries` and
/// `outcome.state`.
///
/// # Errors
/// Returns an error if a transfer fails or rclone cannot be run. Nothing after
/// the failing step runs, so the marker is never written ahead of the objects.
pub fn upload_in_phases(
    rclone: &dyn RcloneRunner,
    payload: &Path,
    destination: &str,
    shape: &PayloadShape,
    entries: &[(&str, &str)],
    outcome: &PayloadOutcome,
) -> anyhow::Result<()> {
    let status = rclone.transfer(
        payload
            .to_str()
            .context("failed to convert the payload path to str")?,
        destination,
        &[],
        false,
    )?;

    anyhow::ensure!(status.success(), "rclone push sync failed");

    for object in &outcome.remove {
        log_info!("removing from remote: {object}");
        rclone.delete_file(&format!("{destination}/{object}"))?;
    }

    let mut marker_state = state::marker_state(shape, entries);
    marker_state.extend(outcome.state.clone());

    let staging = tempfile::tempdir().context("failed to create the marker directory")?;
    marker::write(staging.path(), &marker_state)?;

    let status = rclone.transfer(
        staging
            .path()
            .to_str()
            .context("failed to convert the marker path to str")?,
        destination,
        &[],
        false,
    )?;

    anyhow::ensure!(status.success(), "rclone failed to upload the marker");

    Ok(())
}
