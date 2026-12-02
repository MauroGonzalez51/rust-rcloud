use clap::{Args, Subcommand};

use crate::config::prelude::HookExecType;

/// `rcloud sync` with no subcommand: syncs several paths at once.
#[derive(Debug, Args)]
pub struct SyncBatchArgs {
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "...TAGS",
        help = "comma separated tags to sync"
    )]
    pub tags: Vec<String>,

    #[arg(
        long = "path-id",
        value_name = "PATH_ID",
        help = "id of a path to sync (repeatable)"
    )]
    pub path_ids: Vec<String>,

    #[arg(long, value_enum, help = "Sync direction (asked once when omitted)")]
    pub direction: Option<HookExecType>,

    #[arg(short = 'F', long, help = "Force sending to remote")]
    pub force: bool,

    #[arg(
        short = 'C',
        long,
        help = "Clean target directory before executing workflow"
    )]
    pub clean: bool,

    #[arg(
        long,
        value_name = "KEY=VALUE",
        value_parser = crate::cli::commands::sync::utils::parse_entry,
        help = "Extra metadata to attach on push (repeatable)"
    )]
    pub metadata: Vec<(String, String)>,
}

#[derive(Debug, Subcommand)]
pub enum SyncCommand {
    #[command(about = "Sync a specific path by ID")]
    Path {
        #[arg(value_name = "PATH_ID", help = "ID of the path to sync")]
        path_id: Option<String>,

        #[arg(long, value_enum, help = "Sync direction")]
        direction: Option<HookExecType>,

        #[arg(short = 'F', long, help = "Force sending to remote")]
        force: bool,

        #[arg(
            short = 'C',
            long,
            help = "Clean target directory before executing workflow"
        )]
        clean: bool,

        #[arg(
            long,
            value_name = "KEY=VALUE",
            value_parser = crate::cli::commands::sync::utils::parse_entry,
            help = "Extra metadata to attach on push (repeatable); skips the prompt"
        )]
        metadata: Vec<(String, String)>,
    },
    #[command(about = "Show which paths changed locally or on the remote (no transfer)")]
    Status {
        #[arg(
            long = "path-id",
            value_name = "PATH_ID",
            help = "id of a path to check (repeatable)"
        )]
        path_ids: Vec<String>,

        #[arg(
            long,
            value_delimiter = ',',
            value_name = "...TAGS",
            help = "comma separated tags to check"
        )]
        tags: Vec<String>,
    },
    #[command(about = "Show which files changed locally since the last sync (no transfer)")]
    Diff {
        #[arg(
            long = "path-id",
            value_name = "PATH_ID",
            help = "id of a path to diff (repeatable)"
        )]
        path_ids: Vec<String>,

        #[arg(
            long,
            value_delimiter = ',',
            value_name = "...TAGS",
            help = "comma separated tags to diff"
        )]
        tags: Vec<String>,
    },
}
