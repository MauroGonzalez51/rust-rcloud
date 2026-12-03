use crate::config::prelude::Registry;
use anyhow::Context;
use inquire::{MultiSelect, Text};

/// Prompts for choosing tags.
pub struct TagOption;

impl TagOption {
    /// Every distinct tag used by a path in the registry, sorted.
    fn existing(
        registry: &std::sync::Arc<std::sync::Mutex<Registry>>,
    ) -> anyhow::Result<Vec<String>> {
        let tags: std::collections::BTreeSet<String> = registry
            .lock()
            .map_err(|e| anyhow::anyhow!("{}", e))?
            .paths
            .iter()
            .flat_map(|path| path.tags.clone())
            .collect();

        Ok(tags.into_iter().collect())
    }

    /// Lets the user pick among the tags already in use. Returns an empty list
    /// (without asking) when there are none, or when nothing is selected.
    pub fn select_existing(
        message: &str,
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
    ) -> anyhow::Result<Vec<String>> {
        let existing = Self::existing(&registry)?;

        if existing.is_empty() {
            return Ok(Vec::new());
        }

        MultiSelect::new(message, existing)
            .with_vim_mode(true)
            .prompt()
            .context("failed to select tags")
    }

    /// Picks existing tags, then asks for new ones as a comma-separated list.
    pub fn declare(
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
    ) -> anyhow::Result<Vec<String>> {
        let mut tags = Self::select_existing("Tags (Enter to skip)", registry)?;

        let new_tags = Text::new("New tags (comma-separated, Enter to skip)")
            .prompt()
            .context("failed to get new tags")?;

        for tag in new_tags.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            if !tags.iter().any(|t| t == tag) {
                tags.push(tag.to_string());
            }
        }

        Ok(tags)
    }
}
