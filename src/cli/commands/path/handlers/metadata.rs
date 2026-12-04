use crate::prompts::path;
use crate::{
    cli::{
        context::CommandContext,
        output::{self, Cell, Record, Row},
        progress::Progress,
    },
    engine, log_warn,
};
use anyhow::Context;
use console::Style;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct MetadataRecord {
    id: String,
    remote_path: String,
    metadata: BTreeMap<String, String>,
    #[serde(skip)]
    hash_note: &'static str,
    /// Keys shown dim: the remote's own metadata, listed with `--all`.
    #[serde(skip)]
    system_keys: Vec<String>,
}

impl Record for MetadataRecord {
    fn row(&self) -> Row {
        let key_style = Style::new().bold().cyan();
        let dim = Style::new().dim();

        Row {
            id: self.id.clone(),
            subject: Cell::new(&self.remote_path, Style::new().bold()),
            state: Cell::new(self.hash_note, dim.clone()),
            entries: self
                .metadata
                .iter()
                .map(|(key, value)| match self.system_keys.contains(key) {
                    true => Cell::new(format!("{key} = {value}"), dim.clone()),
                    false => Cell::new(format!("{key} = {value}"), key_style.clone()),
                })
                .collect(),
            ..Row::default()
        }
    }
}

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
        None => path::Prompt::path_config("Path", std::sync::Arc::clone(&context.registry), "--id")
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

    let waiting = Progress::spinner(context.global.verbose, "Reading metadata");

    let remote = engine::remote::Utils::ensure_features(
        std::sync::Arc::clone(&context.registry),
        rclone.as_ref(),
        remote,
    );

    if !engine::state::stores(&remote, &shape) {
        log_warn!("remote '{}' does not store metadata", remote.remote_name);
        return output::print::<MetadataRecord>(context.global.output, &[]);
    }

    let metadata = engine::state::read(rclone.as_ref(), &remote, &remote_path, &shape)?;

    drop(waiting);

    let Some(metadata) = metadata else {
        log_warn!("no metadata found for {}", remote_path);
        return output::print::<MetadataRecord>(context.global.output, &[]);
    };

    let mut shown = engine::user_metadata(&metadata);
    let mut system_keys = Vec::new();

    for (key, value) in &metadata {
        match (key.starts_with("rcloud-"), *context.local.all) {
            (true, _) if key.starts_with(engine::USER_METADATA_PREFIX) => {}
            (true, _) => {
                shown.insert(key.clone(), value.clone());
            }
            (false, true) => {
                shown.insert(key.clone(), value.clone());
                system_keys.push(key.clone());
            }
            (false, false) => {}
        }
    }

    let hash_note = match (
        metadata.get(engine::HASH_METADATA_KEY),
        path_config.hash.as_ref(),
    ) {
        (None, _) => "no hash on remote",
        (Some(_), None) => "local hash: none stored",
        (Some(remote_hash), Some(local_hash)) if remote_hash == local_hash => {
            "local hash: matches remote"
        }
        (Some(_), Some(_)) => "local hash: differs from remote",
    };

    output::print(
        context.global.output,
        &[MetadataRecord {
            id: path_config.id.clone(),
            remote_path,
            metadata: shown,
            hash_note,
            system_keys,
        }],
    )
}
