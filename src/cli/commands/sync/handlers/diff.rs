use crate::prompts::select;
use crate::{
    cli::context::CommandContext,
    engine::{
        diff::{Change, diff},
        manifest,
    },
    log_warn,
    utils::hash::Hash,
};
use console::Style;
use rayon::prelude::*;

#[derive(Clone, Default)]
pub struct LocalArgs<'a> {
    pub path_ids: &'a [String],
    pub tags: &'a [String],
}

pub fn sync_diff(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    let paths = {
        let registry = context.with_registry()?;

        let ids = select::resolve_paths(
            &registry,
            context.local.path_ids,
            context.local.tags,
            "Paths to diff",
        )?;

        registry
            .paths
            .iter()
            .filter(|p| ids.contains(&p.id))
            .cloned()
            .collect::<Vec<_>>()
    };

    if paths.is_empty() {
        log_warn!("no paths to diff");
        return Ok(());
    }

    let scans: Vec<_> = paths
        .par_iter()
        .map(|path| Hash::scan(std::path::Path::new(&path.local_path)).map(|scan| scan.files))
        .collect();

    let bold = Style::new().bold();
    let dim = Style::new().dim();

    for (path, scan) in paths.iter().zip(scans) {
        println!(
            "{} {}",
            bold.apply_to(&path.local_path),
            dim.apply_to(format!("[{}]", path.id))
        );

        let new = match scan {
            Ok(new) => new,
            Err(err) => {
                println!("  {} {err}", Style::new().red().apply_to("error"));
                continue;
            }
        };

        let Some(old) = manifest::load(&context.deps.storage_dir, &path.id) else {
            println!(
                "  {}",
                dim.apply_to("no baseline: sync this path once to record one")
            );
            continue;
        };

        let changes = diff(&old, &new);

        if changes.is_empty() {
            println!("  {}", Style::new().green().apply_to("no changes"));
        }

        for change in changes {
            let (mark, style, file) = match change {
                Change::Added(f) => ("+ added   ", Style::new().green(), f),
                Change::Modified(f) => ("~ modified", Style::new().yellow(), f),
                Change::Deleted(f) => ("- deleted ", Style::new().red(), f),
            };

            println!("  {} {file}", style.apply_to(mark));
        }
    }

    Ok(())
}
