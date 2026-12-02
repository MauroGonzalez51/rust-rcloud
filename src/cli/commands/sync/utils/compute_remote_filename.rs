use crate::{
    config::prelude::{HookConfig, PathConfig, Remote},
    hooks::prelude::ZipLayout,
};

/// Computes the final remote filename based on the applied hooks.
///
/// # Parameters
/// - `hooks`: Slice of hooks to be applied to the file.
/// - `base_name`: The base name of the remote file.
///
/// # Returns
/// A `String` containing the final remote filename, including the extension if required.
///
/// # Example
/// ```rust, ignore
/// let hooks = vec![HookConfig::Zip(Default::default())];
/// let filename = compute_remote_filename(&hooks, "backup");
/// assert_eq!(filename, "backup.zip");
/// ```
pub fn compute_remote_filename(hooks: &[HookConfig], base_name: &str) -> String {
    hooks
        .iter()
        .filter(|hook| hook.modifies_filename())
        .fold(base_name.to_string(), |acc, hook| match hook {
            // A per-file layout is a directory: it keeps the plain name.
            HookConfig::Zip(zip) if zip.layout == ZipLayout::Files => acc,
            HookConfig::Zip(_) => format!("{}.zip", acc),
            HookConfig::Encryption(_) => format!("{}.enc", acc),
            _ => acc,
        })
}

/// Whether the hooks leave the payload as a directory of per-file objects
/// (a Zip hook with [`ZipLayout::Files`]).
pub fn files_layout(hooks: &[HookConfig]) -> bool {
    hooks
        .iter()
        .any(|hook| matches!(hook, HookConfig::Zip(zip) if zip.layout == ZipLayout::Files))
}

/// Resolves the remote filename to use for a pull.
///
/// Prefers `stored` — the filename recorded by the push that created the remote
/// copy (the single source of truth). Falls back to computing it from `hooks`
/// and `remote_path` only when nothing was stored (a path pushed before the
/// filename was tracked, or an external upload). Returns `None` when no
/// filename-modifying hook applies and nothing was stored, meaning the payload
/// keeps its plain `remote_path`.
pub fn resolve_remote_filename(
    stored: Option<&str>,
    hooks: &[HookConfig],
    remote_path: &str,
) -> Option<String> {
    if let Some(name) = stored {
        return Some(name.to_string());
    }

    if hooks.iter().any(|h| h.modifies_filename()) {
        let base = std::path::Path::new(remote_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive");
        return Some(compute_remote_filename(hooks, base));
    }

    None
}

/// Resolves where a path's remote copy lives for a pull.
///
/// Returns the full `remote:path` string and the resolved remote filename
/// (`None` when the payload keeps its plain `remote_path`).
pub fn remote_location(
    remote: &Remote,
    path_config: &PathConfig,
    hooks: &[HookConfig],
) -> (String, Option<String>) {
    let filename = resolve_remote_filename(
        path_config.remote_filename.as_deref(),
        hooks,
        &path_config.remote_path,
    );

    let location = match &filename {
        None => format!("{}:{}", remote.remote_name, path_config.remote_path),
        Some(filename) => {
            let parent = std::path::Path::new(&path_config.remote_path)
                .parent()
                .unwrap_or(std::path::Path::new(""));

            format!(
                "{}:{}",
                remote.remote_name,
                parent.join(filename).to_string_lossy()
            )
        }
    };

    (location, filename)
}
