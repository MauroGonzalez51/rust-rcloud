//! Mirror of `src/cli/output/mod.rs`: how records are rendered.

use console::Style;
use rcloud::cli::output::{Cell, Output, Record, Row, render, render_lines};
use serde::Serialize;

#[derive(Serialize)]
struct Item {
    id: String,
    name: String,
    state: String,
    #[serde(skip)]
    entries: Vec<String>,
}

fn item(id: &str, name: &str, state: &str, entries: &[&str]) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        state: state.into(),
        entries: entries.iter().map(|e| e.to_string()).collect(),
    }
}

impl Record for Item {
    fn row(&self) -> Row {
        Row {
            id: self.id.clone(),
            subject: Cell::plain(&self.name),
            state: Cell::new(&self.state, Style::new().green()),
            entries: self.entries.iter().map(Cell::plain).collect(),
            ..Row::default()
        }
    }
}

fn text(items: &[Item]) -> String {
    let mut out = Vec::new();
    render(&mut out, Output::Text, items).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn text_shows_the_first_eight_characters_of_the_id() {
    let out = text(&[item("42e3839a-3711-4bfc-81fa-3ba0f0e2c979", "a", "ok", &[])]);
    assert!(out.starts_with("42e3839a  a"), "{out}");
    assert!(!out.contains("3711"));
}

#[test]
fn text_keeps_ids_shorter_than_eight() {
    let out = text(&[item("id-1", "a", "ok", &[])]);
    assert!(out.starts_with("id-1  a"), "{out}");
}

#[test]
fn text_aligns_columns_to_the_widest_cell() {
    let out = text(&[
        item("aaaaaaaa", "short", "ok", &[]),
        item("bbbbbbbb", "a much longer name", "changed", &[]),
    ]);
    let lines: Vec<&str> = out.lines().collect();

    // The state column starts at the same offset on every line.
    assert_eq!(lines[0].find("ok"), lines[1].find("changed"), "{out}");
}

#[test]
fn text_indents_entries_under_their_record() {
    let out = text(&[item(
        "aaaaaaaa",
        "a",
        "ok",
        &["+ added   f.txt", "- deleted g.txt"],
    )]);
    let lines: Vec<&str> = out.lines().collect();

    assert_eq!(lines[1], "  + added   f.txt");
    assert_eq!(lines[2], "  - deleted g.txt");
}

#[test]
fn text_has_no_trailing_spaces() {
    let out = text(&[item("aaaaaaaa", "a", "ok", &[])]);
    assert!(out.lines().all(|line| line == line.trim_end()), "{out:?}");
}

#[test]
fn empty_text_prints_nothing() {
    assert_eq!(text(&[]), "");
}

#[test]
fn json_is_an_array_with_the_full_id() {
    let mut out = Vec::new();
    render(
        &mut out,
        Output::Json,
        &[item(
            "42e3839a-3711-4bfc-81fa-3ba0f0e2c979",
            "a",
            "ok",
            &["x"],
        )],
    )
    .unwrap();

    let value: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(value[0]["id"], "42e3839a-3711-4bfc-81fa-3ba0f0e2c979");
    assert_eq!(value[0]["name"], "a");
    assert!(value[0].get("entries").is_none());
}

#[test]
fn empty_json_is_an_empty_array() {
    let mut out = Vec::new();
    render::<_, Item>(&mut out, Output::Json, &[]).unwrap();

    assert_eq!(String::from_utf8(out).unwrap().trim(), "[]");
}

#[test]
fn lines_are_plain_text_or_a_string_array() {
    let lines = vec!["a.txt".to_string(), "b.txt".to_string()];

    let mut out = Vec::new();
    render_lines(&mut out, Output::Text, &lines).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), "a.txt\nb.txt\n");

    let mut out = Vec::new();
    render_lines(&mut out, Output::Json, &lines).unwrap();
    let value: Vec<String> = serde_json::from_slice(&out).unwrap();
    assert_eq!(value, lines);
}
