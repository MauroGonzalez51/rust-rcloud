use crate::config::prelude::Registry;
use anyhow::Context;

/// Resolves the ids of the paths a batch command works on.
///
/// - `ids` and/or `tags` given: the listed paths plus the ones carrying any of
///   the tags, without duplicates (an unknown id is an error).
/// - neither given: a multi-select over every path, all selected by default.
pub fn resolve_paths(
    registry: &Registry,
    ids: &[String],
    tags: &[String],
    message: &str,
) -> anyhow::Result<Vec<String>> {
    if ids.is_empty() && tags.is_empty() {
        let options: Vec<String> = registry
            .paths
            .iter()
            .map(|p| format!("{} -> {}", p.local_path, p.remote_path))
            .collect();

        if options.is_empty() {
            return Ok(Vec::new());
        }

        let all: Vec<usize> = (0..options.len()).collect();

        return Ok(inquire::MultiSelect::new(message, options)
            .with_default(&all)
            .with_vim_mode(true)
            .raw_prompt()
            .map_err(|err| crate::prompts::missing_terminal(err, "--path-id or --tags"))
            .context("failed to select paths")?
            .into_iter()
            .map(|o| registry.paths[o.index].id.clone())
            .collect());
    }

    if let Some(unknown) = ids
        .iter()
        .find(|id| !registry.paths.iter().any(|p| &p.id == *id))
    {
        anyhow::bail!("path '{}' does not exist", unknown);
    }

    Ok(registry
        .paths
        .iter()
        .filter(|p| ids.contains(&p.id) || p.tags.iter().any(|t| tags.contains(t)))
        .map(|p| p.id.clone())
        .collect())
}
