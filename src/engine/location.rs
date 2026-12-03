//! Where a payload lives on the remote: one resolver for push, pull, status
//! and `path metadata`.

use crate::{
    config::prelude::{HookConfig, PathConfig, Remote},
    hooks::prelude::{PayloadKind, PayloadShape},
};
use std::path::Path;

/// Name the remote copy takes when no hook renames it and the path has no file
/// name of its own.
const FALLBACK_NAME: &str = "archive";

/// The last component of `remote_path`, the base every hook name is built on.
pub fn base_name(remote_path: &str) -> &str {
    Path::new(remote_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(FALLBACK_NAME)
}

/// The shape a push of `hooks` leaves at `remote_path`.
pub fn pushed_shape(hooks: &[HookConfig], remote_path: &str) -> PayloadShape {
    PayloadShape::of(hooks, base_name(remote_path))
}

/// The shape of the copy already on the remote: the name the last push
/// recorded wins over the one the hooks compute. Computing it is only for a
/// path pushed before names were recorded, or an external upload.
pub fn recorded_shape(path_config: &PathConfig, hooks: &[HookConfig]) -> PayloadShape {
    let mut shape = pushed_shape(hooks, &path_config.remote_path);

    if let Some(stored) = &path_config.remote_filename {
        shape.name = stored.clone();
    }

    shape
}

/// Where the object or tree of a path is on the remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteLocation {
    /// The full `remote:path` string.
    pub location: String,
    /// The remote filename; `None` when the payload keeps its plain
    /// `remote_path`.
    pub filename: Option<String>,
}

impl RemoteLocation {
    /// Resolves where a payload of this `shape` lives for `path_config`.
    ///
    /// An untouched payload that keeps its name stays at `remote_path` as
    /// written. Anything else sits next to it under the shape's name.
    pub fn of(remote: &Remote, path_config: &PathConfig, shape: &PayloadShape) -> Self {
        let keeps_path = matches!(shape.kind, PayloadKind::Plain)
            && shape.name == base_name(&path_config.remote_path);

        let location = match keeps_path {
            true => format!("{}:{}", remote.remote_name, path_config.remote_path),
            false => {
                let parent = Path::new(&path_config.remote_path)
                    .parent()
                    .unwrap_or(Path::new(""));

                format!(
                    "{}:{}",
                    remote.remote_name,
                    parent.join(&shape.name).to_string_lossy()
                )
            }
        };

        let filename =
            (!keeps_path || path_config.remote_filename.is_some()).then(|| shape.name.clone());

        Self { location, filename }
    }
}
