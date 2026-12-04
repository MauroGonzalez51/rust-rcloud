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
struct RemoteRecord {
    id: String,
    name: String,
    provider: String,
    /// `yes`, `no` or `unknown` (features never detected).
    metadata: &'static str,
}

impl Record for RemoteRecord {
    fn row(&self) -> Row {
        Row {
            id: self.id.clone(),
            subject: Cell::new(
                format!("{} ({})", self.name, self.provider),
                Style::new().green(),
            ),
            state: Cell::new(format!("metadata: {}", self.metadata), Style::new().dim()),
            ..Row::default()
        }
    }
}

pub fn remote_list(context: CommandContext) -> anyhow::Result<()> {
    let records: Vec<RemoteRecord> = context
        .with_registry()?
        .remotes
        .iter()
        .map(|remote| RemoteRecord {
            id: remote.id.clone(),
            name: remote.remote_name.clone(),
            provider: remote.provider.clone(),
            metadata: match (
                remote.supported_features.is_empty(),
                remote.supports_metadata(),
            ) {
                (true, _) => "unknown",
                (false, true) => "yes",
                (false, false) => "no",
            },
        })
        .collect();

    if records.is_empty() {
        log_warn!("no remotes were found");
    }

    output::print(context.global.output, &records)
}
