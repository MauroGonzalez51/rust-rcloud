//! rcloud's own state on the remote (`rcloud-hash`, `rcloud-user-*`), read and
//! written through whichever location the payload shape says: the object's
//! metadata, or the marker file of a tree (see [`marker`](super::marker)).

use crate::{
    config::prelude::Remote,
    hooks::prelude::{PayloadShape, StateLocation},
    ports::RcloneRunner,
};
use std::{collections::BTreeMap, path::Path};

/// Whether the path can keep rcloud state: a payload whose state lives in a
/// marker always can, any other needs a backend that stores object metadata.
pub fn stores(remote: &Remote, shape: &PayloadShape) -> bool {
    shape.state() == StateLocation::Marker || remote.supports_metadata()
}

/// The state of the remote copy at `location`, `None` when there is none
/// (never pushed, an older push, or a backend without metadata).
///
/// # Errors
/// Returns an error if rclone cannot be run.
pub fn read(
    rclone: &dyn RcloneRunner,
    remote: &Remote,
    location: &str,
    shape: &PayloadShape,
) -> anyhow::Result<Option<BTreeMap<String, String>>> {
    match (shape.state(), remote.supports_metadata()) {
        (StateLocation::Marker, _) => super::marker::read(rclone, location),
        (StateLocation::ObjectMetadata, true) => rclone.metadata(location),
        (StateLocation::ObjectMetadata, false) => Ok(None),
    }
}

/// Puts `entries` where the shape keeps state, for the `payload` about to be
/// uploaded. Returns the object metadata the transfer must carry: the entries
/// themselves, or nothing when they went into the payload's marker (so a
/// forced push never rewrites identical files for the state to land).
///
/// # Errors
/// Returns an error if the marker cannot be written.
pub fn attach<'a>(
    shape: &PayloadShape,
    payload: &Path,
    entries: Vec<(&'a str, &'a str)>,
) -> anyhow::Result<Vec<(&'a str, &'a str)>> {
    match shape.state() {
        StateLocation::Marker => {
            super::marker::write(
                payload,
                &entries
                    .iter()
                    .filter(|(_, value)| !value.is_empty())
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect(),
            )?;

            Ok(Vec::new())
        }
        StateLocation::ObjectMetadata => Ok(entries),
    }
}

/// Removes what the state left in a downloaded payload. It is rcloud's own
/// bookkeeping, not payload: the hooks (a decryption, say) must never see it.
/// Absent on older pushes, hence ignored.
pub fn discard(shape: &PayloadShape, downloaded: &Path) {
    if shape.state() == StateLocation::Marker {
        let _ = std::fs::remove_file(downloaded.join(super::marker::MARKER_FILE));
    }
}
