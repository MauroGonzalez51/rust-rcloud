use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum RegistryCommand {
    #[command(about = "Open the registry in $VISUAL or $EDITOR")]
    Edit,
}
