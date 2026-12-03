//! The dependency rule of the layers: `src/engine` and `src/ports` know nothing
//! about how the user is asked or shown anything.
//!
//! They must not import a UI crate (`clap`, `inquire`, `console`, `crossterm`,
//! `ratatui`) nor the layers above them (`crate::cli`, `crate::prompts`,
//! `crate::tui`). The test names the offending file and line.

use std::path::{Path, PathBuf};

const GUARDED: [&str; 2] = ["src/engine", "src/ports"];
const FORBIDDEN_CRATES: [&str; 5] = ["clap", "inquire", "console", "crossterm", "ratatui"];
const FORBIDDEN_MODULES: [&str; 3] = ["cli", "prompts", "tui"];

/// `(line, what)` for every forbidden import in `source`.
fn violations(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut statement = String::new();
    let mut statement_line = 0;

    for (index, raw) in source.lines().enumerate() {
        let line = raw.split("//").next().unwrap_or("");

        if statement.is_empty() && line.trim_start().starts_with("use ")
            || line.trim_start().starts_with("pub use ")
        {
            statement_line = index + 1;
        }

        let collecting = !statement.is_empty() || statement_line == index + 1;

        if collecting {
            statement.push_str(line);
            statement.push(' ');

            if line.contains(';') {
                found.extend(check_use(&statement).map(|what| (statement_line, what)));
                statement.clear();
            }
        } else if let Some(what) = check_path(line) {
            found.push((index + 1, what));
        }
    }

    found
}

/// A fully qualified path in code: `inquire::Select`, `crate::cli::x`.
fn check_path(line: &str) -> Option<String> {
    let compact: String = line.split_whitespace().collect();

    FORBIDDEN_CRATES
        .iter()
        .find(|name| {
            compact
                .match_indices(&format!("{name}::"))
                .any(|(at, _)| !compact[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
        .map(|name| format!("{name}::"))
        .or_else(|| {
            FORBIDDEN_MODULES
                .iter()
                .find(|name| compact.contains(&format!("crate::{name}")))
                .map(|name| format!("crate::{name}"))
        })
}

/// One whole `use` statement, e.g. `use crate::{cli::x, config::Y};`.
fn check_use(statement: &str) -> Option<String> {
    let body = statement
        .trim()
        .trim_start_matches("pub ")
        .trim_start_matches("use ")
        .trim_end_matches(';')
        .trim();
    let compact: String = body.split_whitespace().collect();

    let first = |path: &str| path.split("::").next().unwrap_or("").to_string();

    if let Some(group) = compact
        .strip_prefix("crate::{")
        .and_then(|g| g.strip_suffix('}'))
    {
        return top_level_items(group)
            .into_iter()
            .map(|item| first(&item))
            .find(|name| FORBIDDEN_MODULES.contains(&name.as_str()))
            .map(|name| format!("crate::{name}"));
    }

    if let Some(rest) = compact.strip_prefix("crate::") {
        let name = first(rest);
        return FORBIDDEN_MODULES
            .contains(&name.as_str())
            .then(|| format!("crate::{name}"));
    }

    let name = first(&compact);
    FORBIDDEN_CRATES.contains(&name.as_str()).then_some(name)
}

/// The comma separated items of a `{...}` group, ignoring nested groups.
fn top_level_items(group: &str) -> Vec<String> {
    let (mut items, mut depth, mut current) = (Vec::new(), 0, String::new());

    for c in group.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                items.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }

    items.push(current);
    items
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().filter_map(Result::ok) {
        let path = entry.path();

        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn engine_and_ports_do_not_depend_on_the_ui() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut offenders = Vec::new();

    for dir in GUARDED {
        let mut files = Vec::new();
        rust_files(&root.join(dir), &mut files);
        assert!(!files.is_empty(), "{dir} has no source files: moved?");

        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();

            for (line, what) in violations(&source) {
                offenders.push(format!(
                    "{}:{line}: imports `{what}`",
                    file.strip_prefix(root).unwrap().display()
                ));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "the engine and the ports must not import a UI crate or a layer above them:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn detector_finds_forbidden_imports() {
    let source = "\
use anyhow::Context;
use inquire::Text;
use crate::{config::prelude::*, prompts::path};
use crate::cli::context::CommandContext;
use crate::{
    engine,
    tui::run,
};
fn f() { let _ = console::Style::new(); }
// use clap::Parser;
use crate::config::prelude::Registry;
";

    let found: Vec<_> = violations(source);

    assert_eq!(
        found,
        vec![
            (2, "inquire".to_string()),
            (3, "crate::prompts".to_string()),
            (4, "crate::cli".to_string()),
            (5, "crate::tui".to_string()),
            (9, "console::".to_string()),
        ]
    );
}
