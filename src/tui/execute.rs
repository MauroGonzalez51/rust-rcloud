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
                    context.registry
                ))?;
            }
            PathMenuVariant::Add => {
                path_add(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    PathAddArgs::default()
                ))?;
            }
            PathMenuVariant::Remove => {
                path_remove(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    PathRemoveArgs::default()
                ))?;
            }
            PathMenuVariant::Metadata => {
                path_metadata(command_context!(
                    context.config,
                    context.global,
                    context.registry,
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
                    context.registry
                ))?;
            }
            RemoteMenuVariant::Ls => {
                remote_ls(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    RemoteLsArgs::default()
                ))?;
            }
            RemoteMenuVariant::Add => {
                remote_add(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    RemoteAddArgs::default()
                ))?;
            }
            RemoteMenuVariant::Remove => {
                remote_remove(command_context!(
                    context.config,
                    context.global,
                    context.registry,
                    RemoteRemoveArgs::default()
                ))?;
            }
            RemoteMenuVariant::Update => {
                remote_update(command_context!(
                    context.config,
                    context.global,
                    context.registry,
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
                    SyncSingleArgs::default()
                ))?;
            }
            SyncMenuVariant::All => {
                sync_all(command_context!(
                    context.config,
                    context.global,
                    context.registry,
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
                    context.registry
                ))?;
            }
            _ => unreachable!(),
        },
        RootMenu::Root(_) => unreachable!(),
    }

    Ok(())
}
