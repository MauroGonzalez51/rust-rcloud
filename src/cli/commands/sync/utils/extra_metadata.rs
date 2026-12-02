use anyhow::Context;
use std::collections::BTreeMap;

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

/// Reconciles the user metadata already on the remote object with what the
/// push will attach.
///
/// Every remote user key is offered in a preselected multi-select. Each kept
/// key then asks for its value, prefilled. When `cli` (`--metadata`) carries a
/// different value for a remote key, that value wins as the default and the
/// prompt says which remote value it overwrites. `cli` keys absent from the
/// remote are added as given. With `cli == None`, new keys are then asked in a
/// loop (see [`prompt_new_keys`]).
///
/// Remote keys left out are returned with an empty value (a tombstone), since
/// omitting them would leave them on backends that merge metadata.
///
/// # Errors
/// Returns an error if a prompt fails (e.g. the user cancels).
pub fn reconcile_metadata(
    remote: &BTreeMap<String, String>,
    cli: Option<&[(String, String)]>,
) -> anyhow::Result<Vec<(String, String)>> {
    let remote = user_metadata(remote);
    let cli_entries = cli.unwrap_or_default();

    // (key, default value, overwritten remote value)
    let candidates: Vec<(&String, &String, Option<&String>)> = remote
        .iter()
        .map(
            |(key, old)| match cli_entries.iter().find(|(cli_key, _)| cli_key == key) {
                Some((_, new)) if new != old => (key, new, Some(old)),
                _ => (key, old, None),
            },
        )
        .collect();

    let mut entries: Vec<(String, String)> = Vec::new();

    if !candidates.is_empty() {
        let labels: Vec<String> = candidates
            .iter()
            .map(|(key, value, overwritten)| match overwritten {
                Some(old) => format!("{} = {} (overwrites '{}')", key, value, old),
                None => format!("{} = {}", key, value),
            })
            .collect();
        let all: Vec<usize> = (0..labels.len()).collect();

        let kept = inquire::MultiSelect::new("Remote metadata to keep", labels)
            .with_default(&all)
            .raw_prompt()
            .context("failed to select metadata to keep")?;

        for option in kept {
            let (key, value, overwritten) = candidates[option.index];
            let help = overwritten.map(|old| format!("overwriting remote value '{}'", old));

            let message = format!("Value for '{}'", key);
            let mut prompt = inquire::Text::new(&message).with_initial_value(value);

            if let Some(help) = &help {
                prompt = prompt.with_help_message(help);
            }

            entries.push((
                key.clone(),
                prompt.prompt().context("failed to read metadata value")?,
            ));
        }
    }

    for (key, value) in cli_entries {
        if !remote.contains_key(key) {
            entries.push((key.clone(), value.clone()));
        }
    }

    if cli.is_none() {
        prompt_new_keys(&mut entries)?;
    }

    for key in remote.keys() {
        if !entries.iter().any(|(k, _)| k == key) {
            entries.push((key.clone(), String::new()));
        }
    }

    Ok(entries)
}

/// Interactively collects extra `key -> value` metadata to attach to a push.
///
/// Asks for keys in a loop: Enter on an empty key skips (first round) or
/// finishes (later rounds). Keys using the reserved `rcloud-` prefix and
/// duplicates are rejected and asked again.
///
/// # Errors
/// Returns an error if a prompt fails (e.g. the user cancels).
fn prompt_new_keys(entries: &mut Vec<(String, String)>) -> anyhow::Result<()> {
    let mut added = false;

    loop {
        let message = match added {
            false => "Metadata key (Enter to skip)",
            true => "Metadata key (Enter to finish)",
        };

        let key = inquire::Text::new(message)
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

        let value = inquire::Text::new(&format!("Value for '{}'", key))
            .prompt()
            .context("failed to read metadata value")?;

        entries.push((key.to_string(), value));
        added = true;
    }

    Ok(())
}
