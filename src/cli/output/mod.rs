//! What the commands that print data share: how a record is shown.
//!
//! A command builds its records and hands them to [`print`]; it does not own a
//! format. `text` is for people (one aligned line per record, the id first),
//! `json` is for programs (an array of objects, full ids). Only data goes to
//! stdout: warnings, errors and prompts stay on stderr.

use anyhow::Context;
use clap::ValueEnum;
use console::Style;
use serde::Serialize;
use std::io::Write;

/// Characters of an id shown in `text` output, like an abbreviated git hash.
/// `json` always carries the full id.
pub const SHORT_ID_LEN: usize = 8;

/// How a command prints its data (`--output`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum Output {
    /// Aligned lines for people.
    #[default]
    Text,
    /// One JSON array for programs.
    Json,
}

/// A piece of a text line with the style it is shown in.
#[derive(Debug, Clone)]
pub struct Cell {
    pub text: String,
    pub style: Style,
}

impl Cell {
    pub fn new(text: impl Into<String>, style: Style) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, Style::new())
    }
}

/// The text form of a record: the id, what the record is about, its state and
/// details, in that order for every command. `entries` are nested lines shown
/// indented under the record.
#[derive(Debug, Clone, Default)]
pub struct Row {
    /// Full id; the renderer shows its first [`SHORT_ID_LEN`] characters.
    pub id: String,
    pub subject: Cell,
    pub state: Cell,
    pub detail: Cell,
    pub entries: Vec<Cell>,
}

impl Default for Cell {
    fn default() -> Self {
        Self::plain("")
    }
}

/// A value a command prints: its JSON is its `Serialize` form, its text is
/// [`row`](Self::row).
pub trait Record: Serialize {
    fn row(&self) -> Row;
}

fn short(id: &str) -> String {
    id.chars().take(SHORT_ID_LEN).collect()
}

fn width(rows: &[Row], column: impl Fn(&Row) -> usize) -> usize {
    rows.iter().map(column).max().unwrap_or(0)
}

fn pad(cell: &Cell, to: usize) -> String {
    let fill = to.saturating_sub(console::measure_text_width(&cell.text));
    format!("{}{}", cell.style.apply_to(&cell.text), " ".repeat(fill))
}

fn write_text<W: Write>(out: &mut W, rows: &[Row]) -> std::io::Result<()> {
    let ids: Vec<String> = rows.iter().map(|r| short(&r.id)).collect();
    let id_width = ids.iter().map(|id| id.chars().count()).max().unwrap_or(0);
    let subject_width = width(rows, |r| console::measure_text_width(&r.subject.text));
    let state_width = width(rows, |r| console::measure_text_width(&r.state.text));

    for (row, id) in rows.iter().zip(&ids) {
        let line = format!(
            "{}  {}  {}  {}",
            pad(&Cell::new(id, Style::new().dim()), id_width),
            pad(&row.subject, subject_width),
            pad(&row.state, state_width),
            row.detail.style.apply_to(&row.detail.text),
        );

        writeln!(out, "{}", line.trim_end())?;

        for entry in &row.entries {
            writeln!(out, "  {}", entry.style.apply_to(&entry.text))?;
        }
    }

    Ok(())
}

/// Writes `records` to `out` in `format`.
///
/// # Errors
/// Returns an error if writing fails.
pub fn render<W: Write, R: Record>(
    out: &mut W,
    format: Output,
    records: &[R],
) -> anyhow::Result<()> {
    match format {
        Output::Text => {
            let rows: Vec<Row> = records.iter().map(Record::row).collect();
            write_text(out, &rows).context("failed to write output")
        }
        Output::Json => render_json(out, records),
    }
}

/// Writes `lines` to `out`: one per line in `text`, an array of strings in
/// `json`. For output that is not made of registry records (`remote ls`).
///
/// # Errors
/// Returns an error if writing fails.
pub fn render_lines<W: Write>(out: &mut W, format: Output, lines: &[String]) -> anyhow::Result<()> {
    match format {
        Output::Text => lines
            .iter()
            .try_for_each(|line| writeln!(out, "{line}"))
            .context("failed to write output"),
        Output::Json => render_json(out, lines),
    }
}

fn render_json<W: Write, T: Serialize>(out: &mut W, value: &[T]) -> anyhow::Result<()> {
    serde_json::to_writer_pretty(&mut *out, value).context("failed to write output")?;
    writeln!(out).context("failed to write output")
}

/// A reader that stops early (`| head`) is not a failure of this command.
fn ignore_closed_pipe(result: anyhow::Result<()>) -> anyhow::Result<()> {
    let closed = |err: &anyhow::Error| {
        err.downcast_ref::<std::io::Error>()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe)
            || err
                .downcast_ref::<serde_json::Error>()
                .and_then(serde_json::Error::io_error_kind)
                == Some(std::io::ErrorKind::BrokenPipe)
    };

    match result {
        Err(err) if closed(&err) => Ok(()),
        other => other,
    }
}

/// Prints `records` to stdout in `format`.
///
/// # Errors
/// Returns an error if writing to stdout fails.
pub fn print<R: Record>(format: Output, records: &[R]) -> anyhow::Result<()> {
    ignore_closed_pipe(render(&mut std::io::stdout().lock(), format, records))
}

/// Prints `lines` to stdout in `format`.
///
/// # Errors
/// Returns an error if writing to stdout fails.
pub fn print_lines(format: Output, lines: &[String]) -> anyhow::Result<()> {
    ignore_closed_pipe(render_lines(&mut std::io::stdout().lock(), format, lines))
}
