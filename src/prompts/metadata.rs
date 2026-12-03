//! The terminal [`MetadataResolver`]: reconciles the user metadata already on
//! the remote object with what a push will attach, asking where needed.

use crate::{
    engine::metadata::{RESERVED_PREFIX, user_metadata},
    ports::MetadataResolver,
};
use anyhow::Context;
use std::collections::BTreeMap;

/// The terminal [`MetadataResolver`]: reconciliation prompts.
pub struct PromptMetadataResolver;

impl MetadataResolver for PromptMetadataResolver {
    fn resolve(
        &self,
        remote: &BTreeMap<String, String>,
        requested: Option<&[(String, String)]>,
    ) -> anyhow::Result<Vec<(String, String)>> {
        reconcile_metadata(remote, requested)
    }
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
fn reconcile_metadata(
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
