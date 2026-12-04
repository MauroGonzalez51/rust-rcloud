use crate::prompts::select;
use crate::{
    cli::{
        context::CommandContext,
        output::{self, Cell, Record, Row},
    },
    engine::{
        diff::{Change, diff},
        manifest,
    },
    log_warn,
    utils::hash::Hash,
};
use console::Style;
use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
struct ChangeRecord {
    /// `added`, `modified` or `deleted`.
    kind: &'static str,
    file: String,
}

#[derive(Serialize)]
struct DiffRecord {
    id: String,
    local_path: String,
    /// Whether a previous sync recorded something to compare against.
    baseline: bool,
    error: Option<String>,
    changes: Vec<ChangeRecord>,
}

impl Record for DiffRecord {
    fn row(&self) -> Row {
        let (state, detail) = match (&self.error, self.baseline, self.changes.is_empty()) {
            (Some(error), _, _) => (Cell::new("error", Style::new().red()), error.clone()),
            (None, false, _) => (
                Cell::new("no baseline", Style::new().dim()),
                "sync this path once to record one".to_string(),
            ),
            (None, true, true) => (Cell::new("no changes", Style::new().green()), String::new()),
            (None, true, false) => (
                Cell::new(
                    format!("{} changes", self.changes.len()),
                    Style::new().yellow(),
                ),
                String::new(),
            ),
        };

        Row {
            id: self.id.clone(),
            subject: Cell::plain(&self.local_path),
            state,
            detail: Cell::new(detail, Style::new().dim()),
            entries: self
                .changes
                .iter()
                .map(|change| {
                    let (mark, style) = match change.kind {
                        "added" => ("+ added   ", Style::new().green()),
                        "modified" => ("~ modified", Style::new().yellow()),
                        _ => ("- deleted ", Style::new().red()),
                    };

                    Cell::new(format!("{mark} {}", change.file), style)
                })
                .collect(),
        }
    }
}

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
        return output::print::<DiffRecord>(context.global.output, &[]);
    }

    let scans: Vec<_> = paths
        .par_iter()
        .map(|path| Hash::scan(std::path::Path::new(&path.local_path)).map(|scan| scan.files))
        .collect();

    let records: Vec<DiffRecord> = paths
        .iter()
        .zip(scans)
        .map(|(path, scan)| {
            let mut record = DiffRecord {
                id: path.id.clone(),
                local_path: path.local_path.clone(),
                baseline: false,
                error: None,
                changes: Vec::new(),
            };

            let new = match scan {
                Ok(new) => new,
                Err(err) => {
                    record.error = Some(err.to_string());
                    return record;
                }
            };

            let Some(old) = manifest::load(&context.deps.storage_dir, &path.id) else {
                return record;
            };

            record.baseline = true;
            record.changes = diff(&old, &new)
                .into_iter()
                .map(|change| match change {
                    Change::Added(f) => ChangeRecord {
                        kind: "added",
                        file: f.to_string(),
                    },
                    Change::Modified(f) => ChangeRecord {
                        kind: "modified",
                        file: f.to_string(),
                    },
                    Change::Deleted(f) => ChangeRecord {
                        kind: "deleted",
                        file: f.to_string(),
                    },
                })
                .collect();

            record
        })
        .collect();

    output::print(context.global.output, &records)
}
