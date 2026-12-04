use crate::cli::commands::{
    path::command::PathCommand,
    registry::command::RegistryCommand,
    remote::command::RemoteCommand,
    sync::command::{SyncBatchArgs, SyncCommand},
};
use crate::cli::output::Output;
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Clone, Args)]
pub struct GlobalParameters {
    #[arg(
        short,
        long,
        action = clap::ArgAction::Count,
        help = "Verbosity: -v info, -vv debug, -vvv trace",
        help_heading = "GLOBAL OPTIONS", 
        global = true,
    )]
    pub verbose: u8,

    #[arg(
        long,
        value_enum,
        default_value_t = Output::Text,
        help = "Output format of the commands that print data",
        help_heading = "GLOBAL OPTIONS",
        global = true,
    )]
    pub output: Output,

    #[arg(
        short = 'c',
        long = "config",
        value_name = "FILE",
        help = "Config File (.toml)",
        help_heading = "GLOBAL OPTIONS",
        global = true,
        value_parser = clap::value_parser!(PathBuf),
    )]
    pub config: Option<PathBuf>,

    #[arg(
        short = 'r',
        long = "registry",
        value_name = "FILE",
        help = "Registry File",
        help_heading = "GLOBAL OPTIONS",
        global = true,
        value_parser = clap::value_parser!(PathBuf),
    )]
    pub registry: Option<PathBuf>,

    #[arg(
        long = "rclone",
        value_name = "RCLONE_PATH",
        help = "Path to rclone executable",
        help_heading = "GLOBAL OPTIONS",
        global = true,
        env = "RCLONE_PATH",
        default_value = "rclone"
    )]
    pub rclone: String,
}

impl From<Cli> for GlobalParameters {
    fn from(value: Cli) -> Self {
        let global = value.global;
        Self { ..global }
    }
}

#[derive(Debug, Parser)]
#[command(author, version, about = "rust-rcloud CLI")]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalParameters,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(about = "Manage Remotes")]
    Remote {
        #[command(subcommand)]
        action: RemoteCommand,
    },
    #[command(about = "Manage Paths")]
    Path {
        #[command(subcommand)]
        action: PathCommand,
    },
    #[command(about = "Manage the registry file")]
    Registry {
        #[command(subcommand)]
        action: RegistryCommand,
    },
    #[command(about = "Sync Operations (several paths at once when no subcommand is given)")]
    Sync {
        #[command(flatten)]
        batch: SyncBatchArgs,

        #[command(subcommand)]
        action: Option<SyncCommand>,
    },
    #[command(about = "Configure CLI")]
    Configure,
    #[command(about = "Generate completions for your current shell")]
    Completion {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}
