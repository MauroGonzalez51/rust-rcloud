use crate::tui::utils::prelude::{TreeBuilder, TreeNodeRef};

#[derive(Clone, Debug, PartialEq)]
pub enum RootMenu {
    Root(RootMenuVariant),
    Sync(SyncMenuVariant),
    Path(PathMenuVariant),
    Remote(RemoteMenuVariant),
    Registry(RegistryMenuVariant),
}

#[derive(Clone, Debug, PartialEq)]
pub enum RootMenuVariant {
    Placeholder,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SyncMenuVariant {
    Placeholder,
    Single,
    All,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PathMenuVariant {
    Placeholder,
    List,
    Add,
    Remove,
    Metadata,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RemoteMenuVariant {
    Placeholder,
    List,
    Ls,
    Add,
    Update,
    Remove,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RegistryMenuVariant {
    Placeholder,
    Edit,
}

/// The menu, most used group first. Every entry is unique, which is what lets
/// the current node be found by value.
impl From<RootMenu> for TreeNodeRef<RootMenu> {
    fn from(_val: RootMenu) -> Self {
        TreeBuilder::new(RootMenu::Root(RootMenuVariant::Placeholder))
            .child(
                TreeBuilder::new(RootMenu::Sync(SyncMenuVariant::Placeholder)).with_children(vec![
                    TreeBuilder::new(RootMenu::Sync(SyncMenuVariant::Single)),
                    TreeBuilder::new(RootMenu::Sync(SyncMenuVariant::All)),
                ]),
            )
            .child(
                TreeBuilder::new(RootMenu::Path(PathMenuVariant::Placeholder)).with_children(vec![
                    TreeBuilder::new(RootMenu::Path(PathMenuVariant::List)),
                    TreeBuilder::new(RootMenu::Path(PathMenuVariant::Add)),
                    TreeBuilder::new(RootMenu::Path(PathMenuVariant::Remove)),
                    TreeBuilder::new(RootMenu::Path(PathMenuVariant::Metadata)),
                ]),
            )
            .child(
                TreeBuilder::new(RootMenu::Remote(RemoteMenuVariant::Placeholder)).with_children(
                    vec![
                        TreeBuilder::new(RootMenu::Remote(RemoteMenuVariant::List)),
                        TreeBuilder::new(RootMenu::Remote(RemoteMenuVariant::Ls)),
                        TreeBuilder::new(RootMenu::Remote(RemoteMenuVariant::Add)),
                        TreeBuilder::new(RootMenu::Remote(RemoteMenuVariant::Update)),
                        TreeBuilder::new(RootMenu::Remote(RemoteMenuVariant::Remove)),
                    ],
                ),
            )
            .child(
                TreeBuilder::new(RootMenu::Registry(RegistryMenuVariant::Placeholder))
                    .with_children(vec![TreeBuilder::new(RootMenu::Registry(
                        RegistryMenuVariant::Edit,
                    ))]),
            )
            .build()
    }
}

/// Short labels: the group is already shown next to them, so an entry only
/// names the action.
impl std::fmt::Display for RootMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            RootMenu::Root(RootMenuVariant::Placeholder) => "Main",
            RootMenu::Sync(variant) => match variant {
                SyncMenuVariant::Placeholder => "Sync",
                SyncMenuVariant::Single => "One path",
                SyncMenuVariant::All => "All paths",
            },
            RootMenu::Path(variant) => match variant {
                PathMenuVariant::Placeholder => "Path",
                PathMenuVariant::List => "List",
                PathMenuVariant::Add => "Add",
                PathMenuVariant::Remove => "Remove",
                PathMenuVariant::Metadata => "Metadata",
            },
            RootMenu::Remote(variant) => match variant {
                RemoteMenuVariant::Placeholder => "Remote",
                RemoteMenuVariant::List => "List",
                RemoteMenuVariant::Ls => "Browse files",
                RemoteMenuVariant::Add => "Add",
                RemoteMenuVariant::Update => "Refresh",
                RemoteMenuVariant::Remove => "Remove",
            },
            RootMenu::Registry(variant) => match variant {
                RegistryMenuVariant::Placeholder => "Registry",
                RegistryMenuVariant::Edit => "Edit",
            },
        };

        write!(f, "{}", label)
    }
}
