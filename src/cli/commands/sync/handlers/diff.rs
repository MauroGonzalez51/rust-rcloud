use crate::{
    cli::{
        commands::sync::utils::{self, manifest},
        context::CommandContext,
    },
    log_warn,
    utils::hash::{Files, Hash},
};
use console::Style;
use rayon::prelude::*;

#[derive(Clone, Default)]
pub struct LocalArgs<'a> {
    pub path_ids: &'a [String],
    pub tags: &'a [String],
}

#[derive(Debug, PartialEq)]
enum Change<'a> {
    Added(&'a str),
    Modified(&'a str),
    Deleted(&'a str),
}

/// Both maps are sorted, so the output is too.
fn diff<'a>(old: &'a Files, new: &'a Files) -> Vec<Change<'a>> {
    let mut changes = Vec::new();

    for (file, hash) in new {
        match old.get(file) {
            None => changes.push(Change::Added(file)),
            Some(previous) if previous != hash => changes.push(Change::Modified(file)),
            Some(_) => {}
        }
    }

    changes.extend(
        old.keys()
            .filter(|file| !new.contains_key(*file))
            .map(|file| Change::Deleted(file)),
    );

    changes.sort_by_key(|change| match change {
        Change::Added(f) | Change::Modified(f) | Change::Deleted(f) => *f,
    });

    changes
}

pub fn sync_diff(context: CommandContext<LocalArgs>) -> anyhow::Result<()> {
    let paths = {
        let registry = context.with_registry()?;

        let ids = utils::resolve_paths(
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

        let Some(old) = manifest::load(&path.id) else {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, &str)]) -> Files {
        entries
            .iter()
            .map(|(f, h)| (f.to_string(), h.to_string()))
            .collect()
    }

    #[test]
    fn reports_added_modified_deleted() {
        let old = files(&[("a", "1"), ("b", "1"), ("c", "1")]);
        let new = files(&[("a", "1"), ("b", "2"), ("d", "1")]);

        assert_eq!(
            diff(&old, &new),
            vec![
                Change::Modified("b"),
                Change::Deleted("c"),
                Change::Added("d")
            ]
        );
    }

    #[test]
    fn identical_is_empty() {
        let f = files(&[("a", "1")]);
        assert!(diff(&f, &f).is_empty());
    }
}
