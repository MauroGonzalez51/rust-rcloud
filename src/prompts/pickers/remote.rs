use crate::{config::prelude::*, engine};
use anyhow::Context;
use inquire::Select;

pub struct Prompt;

impl Prompt {
    pub fn remote<F>(
        prompt: &str,
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
        f: Option<F>,
    ) -> anyhow::Result<Remote>
    where
        F: FnOnce(Select<'_, String>) -> Select<'_, String>,
    {
        let options: Vec<(String, String)> = registry
            .lock()
            .map_err(|e| anyhow::anyhow!("{}", e))?
            .remotes
            .iter()
            .map(|r| {
                (
                    format!("{} ({}) [{}]", r.remote_name, r.provider, &r.id[..8]),
                    r.id.clone(),
                )
            })
            .collect();

        let display_options = options.iter().map(|(display, _)| display.clone()).collect();

        let mut select = Select::new(prompt, display_options)
            .with_vim_mode(true)
            .with_page_size(10);

        if let Some(modifier) = f {
            select = modifier(select);
        }

        let selected = select.prompt().context("failed to create select prompt")?;

        let selected_id = &options
            .into_iter()
            .find(|(display, _)| *display == selected)
            .map(|(_, id)| id)
            .ok_or_else(|| anyhow::anyhow!("failed to find selected remote"))?;

        engine::remote::Utils::remote_by_id(registry, selected_id)
    }
}
