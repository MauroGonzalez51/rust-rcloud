use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum PathCommand {
    List,
    Add {
        #[arg(long)]
        remote_id: Option<String>,

        #[arg(long)]
        local_path: Option<String>,

        #[arg(long)]
        remote_path: Option<String>,
    },
    /// Change a path's local path, remote path and hooks
    Edit {
        #[arg(long)]
        id: Option<String>,
    },
    Remove {
        #[arg(long)]
        id: Option<String>,
    },
    /// Show the metadata stored on a path's remote object
    Metadata {
        #[arg(long)]
        id: Option<String>,

        /// Also show the remote's own (system) metadata
        #[arg(long)]
        all: bool,
    },
}
