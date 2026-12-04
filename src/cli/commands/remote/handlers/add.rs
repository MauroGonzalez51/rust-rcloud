use crate::engine;
use crate::{cli::context::CommandContext, config::prelude::*, log_success, log_warn};
use anyhow::Context;
use uuid::Uuid;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub name: &'a Option<String>,
    pub provider: &'a Option<String>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            name: &None,
            provider: &None,
        }
    }
}

struct RemoteOption {
    name: String,
    provider: String,
}

impl std::fmt::Display for RemoteOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, self.provider)
    }
}

pub fn remote_add(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    let rclone = std::sync::Arc::clone(&context.deps.runner);

    let registered: Vec<String> = context
        .with_registry()?
        .remotes
        .iter()
        .map(|r| r.remote_name.clone())
        .collect();

    let remote_name = match context.local.name {
        Some(value) => value.clone(),
        None => {
            let options: Vec<RemoteOption> = rclone
                .list_remotes()
                .context("failed to list rclone remotes")?
                .into_iter()
                .filter(|(name, _)| !registered.contains(name))
                .map(|(name, provider)| RemoteOption { name, provider })
                .collect();

            if options.is_empty() {
                log_warn!("no rclone remotes left to add. configure one with `rclone config`");
                return Ok(());
            }

            inquire::Select::new("Remote", options)
                .with_vim_mode(true)
                .with_page_size(10)
                .prompt()
                .context("failed to select remote")?
                .name
        }
    };

    if registered.contains(&remote_name) {
        anyhow::bail!("remote '{}' is already registered", remote_name);
    }

    let (detected_provider, supported_features) = {
        let _waiting = crate::cli::progress::Progress::spinner(
            context.global.verbose,
            "Detecting remote features",
        );

        engine::remote::Utils::detect(rclone.as_ref(), &remote_name)?
    };

    let provider = context.local.provider.clone().unwrap_or(detected_provider);

    let remote = Remote {
        id: Uuid::new_v4().to_string(),
        remote_name,
        provider,
        supported_features,
    };

    let stores_metadata = remote.supports_metadata();
    let summary = format!("{} ({})", remote.remote_name, remote.provider);

    context
        .with_registry()?
        .tx(|rgx| rgx.remotes.push(remote))
        .context("error inside transaction")?;

    log_success!(
        "added remote {} (metadata: {})",
        summary,
        match stores_metadata {
            true => "supported",
            false => "not supported",
        }
    );

    Ok(())
}
