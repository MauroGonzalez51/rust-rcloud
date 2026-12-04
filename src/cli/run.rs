use crate::{
    cli::{
        commands,
        context::CommandContext,
        parser::{Cli, Commands},
        progress::BarObserver,
    },
    command_context,
    config::prelude::*,
    engine::EngineDeps,
    log_warn,
    prompts::{InteractivePasswordProvider, PromptMetadataResolver},
    rclone::ProcessRcloneRunner,
    tui, use_handlers,
    utils::{LogLevel, Logger, directories, logger},
};
use anyhow::Context;
use clap::{CommandFactory, Parser};
use clap_complete::generate;
use std::io;

use_handlers! {
    simple: {
        (remote, list),
        (path, list),
        (registry, edit),
        (configure, setup)
    },
    with_args: {
        (remote, add),
        (remote, remove),
        (remote, update),
        (remote, ls),
        (path, add),
        (path, edit),
        (path, remove),
        (path, metadata),
        (sync, single),
        (sync, all),
        (sync, status),
        (sync, diff),
    }
}

/// Entry point of the CLI.
///
/// Parses arguments, initializes logging, loads the [`AppConfig`] and
/// [`Registry`], builds a [`CommandContext`](crate::cli::context::CommandContext),
/// and dispatches to the matching command handler. With no subcommand it
/// launches the interactive TUI.
///
/// # Errors
/// Propagates any error from config/registry loading or the invoked handler.
pub fn run() -> anyhow::Result<(), anyhow::Error> {
    let args = Cli::parse();

    Logger::setup(directories().config_dir.join("rcloud.log"))?;

    logger().set_level(LogLevel::from_verbosity(args.global.verbose));

    let config_path = args
        .global
        .config
        .clone()
        .unwrap_or_else(|| directories().config_dir.join("rcloud.toml"));

    let app_config = AppConfig::load(&config_path).unwrap_or_else(|e| {
        if args.global.config.is_none() || config_path.exists() {
            log_warn!("could not load config file: {}", e);
        }

        AppConfig::default()
    });

    let registry_path = args
        .global
        .registry
        .clone()
        .unwrap_or_else(|| directories().config_dir.join("registry.json"));

    if registry_path.is_dir() {
        anyhow::bail!("registry must be a file: {}", registry_path.display());
    }

    let registry = Registry::load(&registry_path).context("failed to load registry")?;

    let Cli { global, command } = args;

    // The composition root: the only place the production collaborators are built.
    let deps = production_deps(
        &global.rclone,
        global.verbose,
        directories().config_dir.clone(),
    );

    let context = command_context!(app_config, global, registry, deps);

    match &command {
        Some(cmd) => match cmd {
            Commands::Remote { action } => match action {
                commands::remote::command::RemoteCommand::List => {
                    remote_list(context)?;
                }

                commands::remote::command::RemoteCommand::Add { name, provider } => {
                    remote_add(context.with_args(RemoteAddArgs { name, provider }))?;
                }

                commands::remote::command::RemoteCommand::Remove { id } => {
                    let id = resolve_remote(&context, id)?;
                    remote_remove(context.with_args(RemoteRemoveArgs { id: &id }))?
                }

                commands::remote::command::RemoteCommand::Update { id, name, provider } => {
                    let id = resolve_remote(&context, id)?;
                    remote_update(context.with_args(RemoteUpdateArgs {
                        id: &id,
                        name,
                        provider,
                    }))?;
                }

                commands::remote::command::RemoteCommand::Ls { path, path_config } => {
                    let path_config = resolve_path(&context, path_config)?;
                    remote_ls(context.with_args(RemoteLsArgs {
                        path,
                        path_config: &path_config,
                    }))?;
                }
            },

            Commands::Path { action } => match action {
                commands::path::command::PathCommand::List => {
                    path_list(context)?;
                }

                commands::path::command::PathCommand::Add {
                    remote_id,
                    local_path,
                    remote_path,
                } => {
                    let remote_id = resolve_remote(&context, remote_id)?;
                    path_add(context.with_args(PathAddArgs {
                        remote_id: &remote_id,
                        local_path,
                        remote_path,
                    }))?;
                }

                commands::path::command::PathCommand::Edit { id } => {
                    let id = resolve_path(&context, id)?;
                    path_edit(context.with_args(PathEditArgs { path_id: &id }))?;
                }

                commands::path::command::PathCommand::Remove { id } => {
                    let id = resolve_path(&context, id)?;
                    path_remove(context.with_args(PathRemoveArgs { path_id: &id }))?;
                }

                commands::path::command::PathCommand::Metadata { id, all } => {
                    let id = resolve_path(&context, id)?;
                    path_metadata(context.with_args(PathMetadataArgs { path_id: &id, all }))?;
                }
            },

            Commands::Registry { action } => match action {
                commands::registry::command::RegistryCommand::Edit => {
                    registry_edit(context)?;
                }
            },

            Commands::Sync { batch, action } => match action {
                None => {
                    let path_ids = resolve_paths(&context, &batch.path_ids)?;
                    sync_all(context.with_args(SyncAllArgs {
                        tags: &batch.tags,
                        path_ids: &path_ids,
                        force: if batch.force { &Some(true) } else { &None },
                        clean: if batch.clean { &Some(true) } else { &None },
                    }))?;
                }

                Some(commands::sync::command::SyncCommand::Status { path_ids, tags }) => {
                    let path_ids = resolve_paths(&context, path_ids)?;
                    sync_status(context.with_args(SyncStatusArgs {
                        path_ids: &path_ids,
                        tags,
                    }))?;
                }

                Some(commands::sync::command::SyncCommand::Diff { path_ids, tags }) => {
                    let path_ids = resolve_paths(&context, path_ids)?;
                    sync_diff(context.with_args(SyncDiffArgs {
                        path_ids: &path_ids,
                        tags,
                    }))?;
                }

                Some(commands::sync::command::SyncCommand::Path {
                    direction,
                    path_id,
                    force,
                    clean,
                    metadata,
                }) => {
                    let metadata = (!metadata.is_empty()).then(|| metadata.clone());
                    let path_id = resolve_path(&context, path_id)?;

                    sync_single(context.with_args(SyncSingleArgs {
                        direction,
                        path_id: &path_id,
                        force: if *force { &Some(true) } else { &None },
                        clean: if *clean { &Some(true) } else { &None },
                        metadata: &metadata,
                    }))?;
                }
            },

            Commands::Configure => configure_setup(context)?,

            Commands::Completion { shell } => {
                let mut cmd = Cli::command();
                generate(*shell, &mut cmd, "rcloud", &mut io::stdout());
                return Ok(());
            }
        },
        None => tui::run::run_tui(context)?,
    }

    Ok(())
}

/// The full id of the path `input` names, or `None` when none was given.
fn resolve_path(
    context: &CommandContext,
    input: &Option<String>,
) -> anyhow::Result<Option<String>> {
    let registry = context.with_registry()?;

    Ok(input
        .as_deref()
        .map(|id| registry.resolve_path_id(id))
        .transpose()?)
}

/// Like [`resolve_path`], for every `--path-id` given.
fn resolve_paths(context: &CommandContext, inputs: &[String]) -> anyhow::Result<Vec<String>> {
    let registry = context.with_registry()?;

    Ok(inputs
        .iter()
        .map(|id| registry.resolve_path_id(id))
        .collect::<Result<_, _>>()?)
}

/// Like [`resolve_path`], for a remote id.
fn resolve_remote(
    context: &CommandContext,
    input: &Option<String>,
) -> anyhow::Result<Option<String>> {
    let registry = context.with_registry()?;

    Ok(input
        .as_deref()
        .map(|id| registry.resolve_remote_id(id))
        .transpose()?)
}

/// The production collaborators: the `rclone` binary at `rclone_path`, terminal
/// prompts, and per-path state under `storage_dir`.
fn production_deps(rclone_path: &str, verbose: u8, storage_dir: std::path::PathBuf) -> EngineDeps {
    EngineDeps {
        runner: std::sync::Arc::new(
            ProcessRcloneRunner::new(rclone_path)
                .with_observer(std::sync::Arc::new(BarObserver::new(verbose))),
        ),
        password: std::sync::Arc::new(InteractivePasswordProvider),
        metadata: std::sync::Arc::new(PromptMetadataResolver),
        storage_dir,
    }
}
