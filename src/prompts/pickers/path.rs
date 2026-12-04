use crate::{config::prelude::*, prompts::remote, utils};
use anyhow::Context;
use inquire::{Confirm, Select, Text};

pub struct Prompt;

impl Prompt {
    pub fn remote_id<F>(
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
        f: Option<F>,
    ) -> anyhow::Result<String>
    where
        F: FnOnce(Select<'_, String>) -> Select<'_, String>,
    {
        let remote =
            remote::Prompt::remote("Remote", registry, f).context("failed to select remote")?;

        Ok(remote.id.clone())
    }

    pub fn path(message: &'static str) -> Text<'static, 'static> {
        Text::new(message).with_validator(inquire::validator::MinLengthValidator::new(1))
    }

    /// Like [`path`](Self::path), prefilled with `initial` for the user to edit.
    pub fn path_with<'a>(message: &'a str, initial: &'a str) -> Text<'a, 'a> {
        Text::new(message)
            .with_initial_value(initial)
            .with_validator(inquire::validator::MinLengthValidator::new(1))
    }

    /// Asks which path to use. `pass_instead` names the option or argument that
    /// answers the question without a terminal, for the error shown when there
    /// is none.
    pub fn path_config(
        prompt: &str,
        registry: std::sync::Arc<std::sync::Mutex<Registry>>,
        pass_instead: &str,
    ) -> anyhow::Result<String> {
        let options: Vec<(String, String)> = registry
            .lock()
            .map_err(|e| anyhow::anyhow!("{}", e))?
            .paths
            .iter()
            .map(|p| {
                (
                    format!("{} -> {}", p.local_path, p.remote_path),
                    p.id.clone(),
                )
            })
            .collect();

        let display_options = options.iter().map(|(display, _)| display.clone()).collect();

        let selected = Select::new(prompt, display_options)
            .with_vim_mode(true)
            .with_page_size(10)
            .prompt()
            .map_err(|err| crate::prompts::missing_terminal(err, pass_instead))
            .context("failed to create select prompt")?;

        let selected_id = &options
            .into_iter()
            .find(|(display, _)| *display == selected)
            .map(|(_, id)| id)
            .ok_or_else(|| anyhow::anyhow!("failed to find selected path"))?;

        Ok(selected_id.clone())
    }
}

/// Expands `input` into an absolute local path. When it does not exist, offers
/// to create it (a file when it has an extension, a directory otherwise).
///
/// Returns `None` when the user declines to create it.
pub fn resolve_local_path(input: &str) -> anyhow::Result<Option<String>> {
    let expanded_path = match utils::expand_path(input) {
        Ok(path) => path,
        Err(_) => {
            let expanded = shellexpand::tilde(input).to_string();

            let create = Confirm::new("Local path does not exist. Create it?")
                .with_default(true)
                .prompt()
                .context("failed to get confirmation")?;

            if !create {
                return Ok(None);
            }

            let path = std::path::Path::new(&expanded);

            let is_file =
                path.extension().is_some() && !expanded.ends_with('/') && !expanded.ends_with('\\');

            if is_file {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).with_context(|| {
                        format!(
                            "failed to create parent directory for file: {}",
                            path.display()
                        )
                    })?;
                }

                std::fs::File::create(path)
                    .with_context(|| format!("failed to create file: {}", path.display()))?;
            } else {
                std::fs::create_dir_all(path)
                    .with_context(|| format!("failed to create directory: {}", path.display()))?;
            }

            utils::expand_path(input).with_context(|| {
                format!("failed to expand local path after creating it: {:?}", input)
            })?
        }
    };

    Ok(Some(expanded_path.to_string_lossy().to_string()))
}
