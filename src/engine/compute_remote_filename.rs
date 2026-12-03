use crate::{
    config::prelude::HookConfig,
    hooks::prelude::{PayloadKind, PayloadShape},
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
// The binary reads the shape directly; this stays for the library API and its tests.
#[allow(dead_code)]
pub fn compute_remote_filename(hooks: &[HookConfig], base_name: &str) -> String {
    PayloadShape::of(hooks, base_name).name
}

/// Whether the hooks leave the payload as a directory of per-file objects
/// (a Zip hook with [`ZipLayout::Files`](crate::hooks::prelude::ZipLayout::Files)).
// The binary reads the shape directly; this stays for the library API and its tests.
#[allow(dead_code)]
pub fn files_layout(hooks: &[HookConfig]) -> bool {
    PayloadShape::of(hooks, "").is_tree()
}

/// Resolves the remote filename to use for a pull.
///
/// Prefers `stored` — the filename recorded by the push that created the remote
/// copy (the single source of truth). Falls back to computing it from `hooks`
/// and `remote_path` only when nothing was stored (a path pushed before the
/// filename was tracked, or an external upload). Returns `None` when no
/// filename-modifying hook applies and nothing was stored, meaning the payload
/// keeps its plain `remote_path`.
// The binary reads the shape directly; this stays for the library API and its tests.
#[allow(dead_code)]
pub fn resolve_remote_filename(
    stored: Option<&str>,
    hooks: &[HookConfig],
    remote_path: &str,
) -> Option<String> {
    if let Some(name) = stored {
        return Some(name.to_string());
    }

    let shape = PayloadShape::of(hooks, super::location::base_name(remote_path));

    (shape.kind != PayloadKind::Plain).then_some(shape.name)
}
