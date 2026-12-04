use crate::cli::{context::CommandContext, output, progress::Progress};
use crate::prompts::path;
use crate::{ports::RcloneRunner, rclone::ProcessRcloneRunner};
use anyhow::Context;

fn list_and_print(
    rclone_path: &str,
    path: &str,
    format: output::Output,
    verbose: u8,
) -> anyhow::Result<()> {
    let runner = ProcessRcloneRunner::new(rclone_path);
    let waiting = Progress::spinner(verbose, "Listing");

    let entries = runner
        .list(path)
        .with_context(|| format!("failed to execute rclone ls {}", path))?;

    drop(waiting);

    let lines: Vec<String> = entries.iter().map(ToString::to_string).collect();

    output::print_lines(format, &lines)
}

#[derive(Clone)]
pub struct LocalArgs<'a> {
    pub path: &'a Option<String>,
    pub path_config: &'a Option<String>,
}

impl<'a> Default for LocalArgs<'a> {
    fn default() -> Self {
        Self {
            path: &None,
            path_config: &None,
        }
    }
}

pub fn remote_ls(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    if let Some(path) = context.local.path {
        list_and_print(
            &context.global.rclone,
            path,
            context.global.output,
            context.global.verbose,
        )?;
        return Ok(());
    }

    let path_id = match context.local.path_config {
        Some(id) => id,
        None => &path::Prompt::path_config(
            "Path",
            std::sync::Arc::clone(&context.registry),
            "--path-config or a remote path",
        )
        .context("failed to select path")?,
    };

    let binding = context.with_registry()?;

    let path_config = binding
        .paths
        .iter()
        .find(|p| p.id == *path_id)
        .ok_or_else(|| anyhow::anyhow!("path does not exists"))?;

    let remote_config = binding
        .remotes
        .iter()
        .find(|r| r.id == *path_config.remote_id)
        .ok_or_else(|| anyhow::anyhow!("remote does not exists"))?;

    list_and_print(
        &context.global.rclone,
        &format!("{}:{}", remote_config.remote_name, path_config.remote_path),
        context.global.output,
        context.global.verbose,
    )?;

    Ok(())
}
