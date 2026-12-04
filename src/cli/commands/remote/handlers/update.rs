use crate::engine;
use crate::prompts::remote;
use crate::{
    cli::context::CommandContext, config::prelude::Remote, log_debug, log_success, log_warn,
};
use anyhow::Context;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub id: &'a Option<String>,
    pub name: &'a Option<String>,
    pub provider: &'a Option<String>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            id: &None,
            name: &None,
            provider: &None,
        }
    }
}

pub fn remote_update(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    if context.with_registry()?.remotes.is_empty() {
        log_warn!("no remotes configured");
        return Ok(());
    }

    let remote_info = match context.local.id {
        Some(value) => {
            if !context
                .with_registry()?
                .remotes
                .iter()
                .any(|r| r.id == *value)
            {
                anyhow::bail!("remote with id '{}' not found", value);
            }

            engine::remote::Utils::remote_by_id(std::sync::Arc::clone(&context.registry), value)
                .context("remote not found")?
        }
        None => remote::Prompt::remote::<fn(inquire::Select<String>) -> inquire::Select<String>>(
            "Remote to update",
            std::sync::Arc::clone(&context.registry),
            None,
        )
        .context("failed to execute prompt")?,
    };

    log_debug!("using remote_info: {:?}", remote_info);

    let rclone = std::sync::Arc::clone(&context.deps.runner);

    let name = context
        .local
        .name
        .clone()
        .unwrap_or_else(|| remote_info.remote_name.clone());

    let (detected_provider, supported_features) = {
        let _waiting = crate::cli::progress::Progress::spinner(
            context.global.verbose,
            "Detecting remote features",
        );

        engine::remote::Utils::detect(rclone.as_ref(), &name)?
    };

    let provider = context.local.provider.clone().unwrap_or(detected_provider);

    let stores_metadata = Remote {
        supported_features: supported_features.clone(),
        ..remote_info.clone()
    }
    .supports_metadata();

    context
        .with_registry()?
        .tx(|rgx| {
            if let Some(remote) = rgx.remotes.iter_mut().find(|r| r.id == *remote_info.id) {
                remote.remote_name = name.clone();
                remote.provider = provider.clone();
                remote.supported_features = supported_features.clone();
            }
        })
        .context("failed to execute transaction")?;

    log_success!(
        "updated remote {} ({}) (metadata: {})",
        name,
        provider,
        match stores_metadata {
            true => "supported",
            false => "not supported",
        }
    );

    Ok(())
}
