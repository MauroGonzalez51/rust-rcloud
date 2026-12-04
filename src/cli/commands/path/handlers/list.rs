use crate::{
    cli::{
        context::CommandContext,
        output::{self, Cell, Record, Row},
    },
    log_warn,
};
use console::Style;
use serde::Serialize;

#[derive(Serialize)]
struct PathRecord {
    id: String,
    local_path: String,
    remote_path: String,
    remote_id: String,
    hooks: usize,
    tags: Vec<String>,
}

impl Record for PathRecord {
    fn row(&self) -> Row {
        Row {
            id: self.id.clone(),
            subject: Cell::plain(format!("{} -> {}", self.local_path, self.remote_path)),
            state: Cell::new(format!("{} hooks", self.hooks), Style::new().magenta()),
            detail: match self.tags.is_empty() {
                true => Cell::default(),
                false => Cell::new(
                    format!("tags: {}", self.tags.join(", ")),
                    Style::new().dim().italic(),
                ),
            },
            ..Row::default()
        }
    }
}

pub fn path_list(context: CommandContext) -> anyhow::Result<()> {
    let records: Vec<PathRecord> = context
        .with_registry()?
        .paths
        .iter()
        .map(|path| PathRecord {
            id: path.id.clone(),
            local_path: path.local_path.clone(),
            remote_path: path.remote_path.clone(),
            remote_id: path.remote_id.clone(),
            hooks: path.hooks.pull.len() + path.hooks.push.len(),
            tags: path.tags.clone(),
        })
        .collect();

    if records.is_empty() {
        log_warn!("no paths configured");
    }

    output::print(context.global.output, &records)
}
