use crate::config::prelude::{Registry, TagOption};

pub fn declare_tags(
    registry: std::sync::Arc<std::sync::Mutex<Registry>>,
) -> anyhow::Result<Vec<String>> {
    TagOption::declare(registry)
}
