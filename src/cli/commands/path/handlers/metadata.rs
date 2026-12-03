use crate::prompts::path;
use crate::{cli::context::CommandContext, engine, log_warn};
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

    let shape = engine::location::recorded_shape(&path_config, &path_config.hooks.pull);
    let remote_path = engine::RemoteLocation::of(&remote, &path_config, &shape).location;

    let rclone = std::sync::Arc::clone(&context.deps.runner);

    let remote = engine::remote::Utils::ensure_features(
        std::sync::Arc::clone(&context.registry),
        rclone.as_ref(),
        remote,
    );

    if !engine::state::stores(&remote, &shape) {
        println!(
            "{}",
            Style::new().dim().apply_to(format!(
                "remote '{}' does not store metadata",
                remote.remote_name
            ))
        );
        return Ok(());
    }

    let Some(metadata) = engine::state::read(rclone.as_ref(), &remote, &remote_path, &shape)?
    else {
        log_warn!("no metadata found for {}", remote_path);
        return Ok(());
    };

    let key_style = Style::new().bold().cyan();
    let dim_style = Style::new().dim();

    println!("{}", Style::new().bold().apply_to(&remote_path));

    for (key, value) in &engine::user_metadata(&metadata) {
        println!("  {} = {}", key_style.apply_to(key), value);
    }

    for (key, value) in &metadata {
        match (key.starts_with("rcloud-"), *context.local.all) {
            (true, _) if key.starts_with(engine::USER_METADATA_PREFIX) => {}
            (true, _) => println!("  {} = {}", key_style.apply_to(key), value),
            (false, true) => println!("  {}", dim_style.apply_to(format!("{} = {}", key, value))),
            (false, false) => {}
        }
    }

    match (
        metadata.get(engine::HASH_METADATA_KEY),
        path_config.hash.as_ref(),
    ) {
        (None, _) => println!(
            "{}",
            dim_style.apply_to(format!("no {} on remote", engine::HASH_METADATA_KEY))
        ),
        (Some(_), None) => println!("{}", dim_style.apply_to("local hash: none stored")),
        (Some(remote_hash), Some(local_hash)) if remote_hash == local_hash => {
            println!("{}", dim_style.apply_to("local hash: matches remote"))
        }
        (Some(_), Some(_)) => println!("{}", dim_style.apply_to("local hash: differs from remote")),
    }

    Ok(())
}
