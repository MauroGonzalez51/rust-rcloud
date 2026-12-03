use std::collections::BTreeMap;

/// Prefix reserved for metadata keys that rcloud manages itself.
pub const RESERVED_PREFIX: &str = "rcloud-";

/// Parses a `KEY=VALUE` command-line entry (splitting on the first `=`).
///
/// Used as a clap `value_parser`, so errors are plain strings.
///
/// # Errors
/// Returns a message if there is no `=`, the key is empty, or the key uses the
/// reserved `rcloud-` prefix.
pub fn parse_entry(raw: &str) -> Result<(String, String), String> {
    let (key, value) = raw
        .split_once('=')
        .ok_or_else(|| format!("expected KEY=VALUE, got '{}'", raw))?;

    let key = key.trim();

    if key.is_empty() {
        return Err("metadata key cannot be empty".to_string());
    }

    if key.starts_with(RESERVED_PREFIX) {
        return Err(format!(
            "keys starting with '{}' are reserved",
            RESERVED_PREFIX
        ));
    }

    Ok((key.to_string(), value.to_string()))
}

/// Fails if two entries share a key.
///
/// # Errors
/// Returns an error naming the first duplicated key.
pub fn ensure_unique(entries: &[(String, String)]) -> anyhow::Result<()> {
    for (i, (key, _)) in entries.iter().enumerate() {
        if entries[..i].iter().any(|(k, _)| k == key) {
            anyhow::bail!("metadata key '{}' given more than once", key);
        }
    }

    Ok(())
}

/// Remote key prefix under which user-defined metadata is stored, so it can be
/// told apart from rcloud's own keys (`rcloud-hash`) and from whatever the
/// backend adds (`mtime`, `owner`, ...).
pub const USER_METADATA_PREFIX: &str = "rcloud-user-";

/// Extracts the user-defined metadata from a remote object's metadata: keys
/// under [`USER_METADATA_PREFIX`], prefix stripped. Empty values are tombstones
/// (some backends, e.g. Drive, merge metadata and cannot delete a key), so they
/// count as absent.
pub fn user_metadata(remote: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    remote
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .filter_map(|(key, value)| {
            key.strip_prefix(USER_METADATA_PREFIX)
                .map(|key| (key.to_string(), value.clone()))
        })
        .collect()
}
