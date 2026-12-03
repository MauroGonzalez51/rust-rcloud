//! Per-file hashes of a path as of its last successful sync.
//!
//! `PathConfig.hash` only says *that* content changed; this snapshot lets
//! `sync diff` say *which* files. Stored beside the registry, one file per path.

use crate::{log_warn, utils::hash::Files};
use std::path::{Path, PathBuf};

fn file(storage_dir: &Path, path_id: &str) -> PathBuf {
    storage_dir
        .join("manifests")
        .join(format!("{path_id}.json"))
}

/// Best effort: the sync already succeeded, so a failure only warns.
pub fn save(storage_dir: &Path, path_id: &str, files: &Files) {
    let file = file(storage_dir, path_id);

    let result = (|| -> anyhow::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }

        Ok(std::fs::write(&file, serde_json::to_vec(files)?)?)
    })();

    if let Err(err) = result {
        log_warn!("failed to save sync manifest: {err}");
    }
}

/// Forgets the snapshot, e.g. when the path now points somewhere else and the
/// old one no longer describes what the remote holds. Best effort.
pub fn remove(storage_dir: &Path, path_id: &str) {
    let _ = std::fs::remove_file(file(storage_dir, path_id));
}

/// `None` when the path has not been synced since manifests existed.
pub fn load(storage_dir: &Path, path_id: &str) -> Option<Files> {
    serde_json::from_slice(&std::fs::read(file(storage_dir, path_id)).ok()?).ok()
}

/// Files in `old` that `new` no longer has, in sorted order.
pub fn removed<'a>(old: &'a Files, new: &std::collections::BTreeSet<String>) -> Vec<&'a str> {
    old.keys()
        .filter(|file| !new.contains(*file))
        .map(String::as_str)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_lists_only_files_gone_from_new() {
        let files = |names: &[&str]| -> Files {
            names.iter().map(|n| (n.to_string(), "h".into())).collect()
        };

        let old = files(&["a", "b", "c"]);
        let new = ["b", "d"].iter().map(|n| n.to_string()).collect();

        assert_eq!(removed(&old, &new), ["a", "c"]);
    }
}
