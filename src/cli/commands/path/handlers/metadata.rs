use crate::{
    cli::{
        commands::{path::utils::path, remote::utils::remote, sync::utils},
        context::CommandContext,
    },
    hooks::prelude::HookDependencies,
    log_warn,
};
use anyhow::Context;
use console::Style;

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub path_id: &'a Option<String>,
    pub all: &'a bool,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            path_id: &None,
            all: &false,
        }
    }
}

pub fn path_metadata(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    if context.with_registry()?.paths.is_empty() {
        log_warn!("no paths configured");
        return Ok(());
    }

    let path_id = match context.local.path_id {
        Some(value) => value.clone(),
        None => path::Prompt::path_config("Path", std::sync::Arc::clone(&context.registry))
            .context("failed to select path config")?
            .clone(),
    };

    let (path_config, remote) = {
        let registry = context.with_registry()?;

        let path_config = registry
            .paths
            .iter()
            .find(|p| p.id == path_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("path not found"))?;

        let remote = registry
            .remotes
            .iter()
            .find(|r| r.id == path_config.remote_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("remote does not exists"))?;

        (path_config, remote)
    };

    let (remote_path, _) = utils::remote_location(&remote, &path_config, &path_config.hooks.pull);

    let rclone = HookDependencies::production(&context.global.rclone).rclone;

    let remote = remote::Utils::ensure_features(
        std::sync::Arc::clone(&context.registry),
        rclone.as_ref(),
        remote,
    );

    if !remote.supports_metadata() {
        println!(
            "{}",
            Style::new().dim().apply_to(format!(
                "remote '{}' does not store metadata",
                remote.remote_name
            ))
        );
        return Ok(());
    }

    let Some(metadata) = rclone.metadata(&remote_path)? else {
        log_warn!("no metadata found for {}", remote_path);
        return Ok(());
    };

    let key_style = Style::new().bold().cyan();
    let dim_style = Style::new().dim();

    println!("{}", Style::new().bold().apply_to(&remote_path));

    let user = utils::user_metadata(&metadata);

    if *context.local.all {
        for (key, value) in &user {
            println!("  {} = {}", key_style.apply_to(key), value);
        }
    }

    for (key, value) in &metadata {
        let is_user = key.starts_with(utils::USER_METADATA_PREFIX);

        if is_user || (!*context.local.all && key != utils::HASH_METADATA_KEY) {
            continue;
        }

        match key.starts_with("rcloud-") {
            true => println!("  {} = {}", key_style.apply_to(key), value),
            false => println!("  {}", dim_style.apply_to(format!("{} = {}", key, value))),
        }
    }

    match (
        metadata.get(utils::HASH_METADATA_KEY),
        path_config.hash.as_ref(),
    ) {
        (None, _) => println!(
            "{}",
            dim_style.apply_to(format!("no {} on remote", utils::HASH_METADATA_KEY))
        ),
        (Some(_), None) => println!("{}", dim_style.apply_to("local hash: none stored")),
        (Some(remote_hash), Some(local_hash)) if remote_hash == local_hash => {
            println!("{}", dim_style.apply_to("local hash: matches remote"))
        }
        (Some(_), Some(_)) => println!("{}", dim_style.apply_to("local hash: differs from remote")),
    }

    Ok(())
}
