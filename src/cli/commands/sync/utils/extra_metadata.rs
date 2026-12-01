use anyhow::Context;

/// Prefix reserved for metadata keys that rcloud manages itself.
const RESERVED_PREFIX: &str = "rcloud-";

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

/// Interactively collects extra `key -> value` metadata to attach to a push.
///
/// Asks `y/n` first (default no), then loops over key/value prompts until an
/// empty key is entered. Keys using the reserved `rcloud-` prefix and
/// duplicates are rejected and asked again.
///
/// # Errors
/// Returns an error if a prompt fails (e.g. the user cancels).
pub fn prompt_extra_metadata() -> anyhow::Result<Vec<(String, String)>> {
    let mut entries: Vec<(String, String)> = Vec::new();

    if !inquire::Confirm::new("Add extra metadata?")
        .with_default(false)
        .prompt()
        .context("failed to prompt user")?
    {
        return Ok(entries);
    }

    loop {
        let key = inquire::Text::new("Key (empty to finish):")
            .prompt()
            .context("failed to read metadata key")?;
        let key = key.trim();

        if key.is_empty() {
            break;
        }

        if key.starts_with(RESERVED_PREFIX) {
            crate::log_warn!("keys starting with '{}' are reserved", RESERVED_PREFIX);
            continue;
        }

        if entries.iter().any(|(k, _)| k == key) {
            crate::log_warn!("key '{}' already added", key);
            continue;
        }

        let value = inquire::Text::new(&format!("Value for '{}':", key))
            .prompt()
            .context("failed to read metadata value")?;

        entries.push((key.to_string(), value));
    }

    Ok(entries)
}
