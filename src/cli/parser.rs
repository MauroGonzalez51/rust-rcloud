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
    #[cfg(feature = "embedded")]
    #[command(
        about = "Run the embedded rclone with the given arguments (rcloud rclone config, ...)",
        disable_help_flag = true,
        disable_version_flag = true
    )]
    Rclone {
        /// Arguments passed to rclone as they are.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    #[command(about = "Generate completions for your current shell")]
    Completion {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

/// `rcloud rclone ...` parsed on its own: without rcloud's global options,
/// every argument after `rclone` (`-v`, `--config`, `--help`) is rclone's.
#[cfg(feature = "embedded")]
#[derive(Debug, Parser)]
#[command(name = "rcloud", disable_help_flag = true, disable_version_flag = true)]
pub struct RcloneCli {
    #[command(subcommand)]
    pub command: RcloneCommand,
}

#[cfg(feature = "embedded")]
#[derive(Debug, Subcommand)]
pub enum RcloneCommand {
    #[command(disable_help_flag = true, disable_version_flag = true)]
    Rclone {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[cfg(all(test, feature = "embedded"))]
mod tests {
    use super::*;

    fn rclone_args(argv: &[&str]) -> Option<Vec<String>> {
        match RcloneCli::try_parse_from(argv) {
            Ok(RcloneCli {
                command: RcloneCommand::Rclone { args },
            }) => Some(args),
            Err(_) => None,
        }
    }

    #[test]
    fn rclone_gets_every_argument_after_the_subcommand() {
        assert_eq!(
            rclone_args(&[
                "rcloud", "rclone", "-vv", "--config", "x.conf", "ls", "drive:"
            ]),
            Some(
                ["-vv", "--config", "x.conf", "ls", "drive:"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    #[test]
    fn rclone_help_and_version_are_rclones() {
        assert_eq!(
            rclone_args(&["rcloud", "rclone", "--help"]),
            Some(vec!["--help".to_string()])
        );
        assert_eq!(
            rclone_args(&["rcloud", "rclone", "--version"]),
            Some(vec!["--version".to_string()])
        );
    }

    #[test]
    fn bare_rclone_runs_with_no_arguments() {
        assert_eq!(rclone_args(&["rcloud", "rclone"]), Some(vec![]));
    }

    #[test]
    fn anything_else_is_left_to_cli() {
        assert_eq!(rclone_args(&["rcloud", "sync", "rclone"]), None);
        assert_eq!(rclone_args(&["rcloud", "--help"]), None);
        assert_eq!(rclone_args(&["rcloud"]), None);
    }
}
