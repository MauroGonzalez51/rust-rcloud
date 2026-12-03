use crate::{
    cli::context::CommandContext,
    command_context,
    tui::commands::{
        PathMenuVariant, RegistryMenuVariant, RemoteMenuVariant, RootMenu, SyncMenuVariant,
    },
    use_handlers,
};

use_handlers! {
    simple: {
        (path, list),
        (remote, list),
        (registry, edit),
    },
    with_args: {
        (path, add),
        (path, remove),
        (path, metadata),
        (remote, ls),
        (remote, add),
        (remote, remove),
        (remote, update),
        (sync, single),
        (sync, all)
    }
}

/// Runs the command behind a leaf menu entry on the normal screen.
pub fn execute(context: CommandContext, action: &RootMenu) -> anyhow::Result<()> {
    match action {
        RootMenu::Path(variant) => match variant {
            PathMenuVariant::List => {
                path_list(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps
                ))?;
            }
            PathMenuVariant::Add => {
                path_add(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    PathAddArgs::default()
                ))?;
            }
            PathMenuVariant::Remove => {
                path_remove(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    PathRemoveArgs::default()
                ))?;
            }
            PathMenuVariant::Metadata => {
                path_metadata(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    PathMetadataArgs::default()
                ))?;
            }
            _ => unreachable!(),
        },
        RootMenu::Remote(variant) => match variant {
            RemoteMenuVariant::List => {
                remote_list(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps
                ))?;
            }
            RemoteMenuVariant::Ls => {
                remote_ls(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    RemoteLsArgs::default()
                ))?;
            }
            RemoteMenuVariant::Add => {
                remote_add(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    RemoteAddArgs::default()
                ))?;
            }
            RemoteMenuVariant::Remove => {
                remote_remove(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    RemoteRemoveArgs::default()
                ))?;
            }
            RemoteMenuVariant::Update => {
                remote_update(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    RemoteUpdateArgs::default()
                ))?;
            }
            _ => unreachable!(),
        },
        RootMenu::Sync(variant) => match variant {
            SyncMenuVariant::Single => {
                sync_single(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    SyncSingleArgs::default()
                ))?;
            }
            SyncMenuVariant::All => {
                sync_all(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps,
                    SyncAllArgs::default()
                ))?;
            }
            _ => unreachable!(),
        },
        RootMenu::Registry(variant) => match variant {
            RegistryMenuVariant::Edit => {
                registry_edit(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    context.deps
                ))?;
            }
            _ => unreachable!(),
        },
        RootMenu::Root(_) => unreachable!(),
    }

    Ok(())
}
