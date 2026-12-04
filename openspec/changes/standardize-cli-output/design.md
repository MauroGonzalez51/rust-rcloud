## Context

Six handlers print data with ad hoc `println!` and `console::Style`:
`path/handlers/list.rs`, `remote/handlers/list.rs`, `remote/handlers/ls.rs`,
`sync/handlers/status.rs`, `sync/handlers/diff.rs` and
`path/handlers/metadata.rs`. The logger already sends warn/error to stderr and
the rest to stdout, but `remote list` bypasses it. `console::Style` already
drops color when stdout is not a terminal, so no color work is needed beyond
keeping that behavior. `serde_json` is already a dependency.

## Goals / Non-Goals

**Goals:**
- Commands stop owning their format: they build records, one renderer prints.
- A stable JSON shape per command, and one text shape for all.

**Non-Goals:**
- Chaining (`sync` reading ids from stdin). Separate change.
- JSON for interactive flows, `configure`, add/edit/remove, or `sync path/all`.
- Changing the logger levels or log file.

## Decisions

**Records are data, renderers are shared.** A new module `src/cli/output/`
holds a `Row` (id, subject, state, detail) for the flat text shape, and each
command defines a `Serialize` struct for its JSON record. The handler builds
`Vec<Record>` once and calls `output::print(format, &records)`. Text rendering
needs per-command fields, so each record type implements a small trait
`Record: Serialize` with `fn row(&self) -> Row` and optional `fn entries(&self)
-> Vec<String>` for nested lines (`sync diff`, `path metadata`). JSON is then
`serde_json::to_writer_pretty` of the slice, with no per-command JSON code.
Alternative considered: a free-form `serde_json::Value` per command. Rejected:
no compile-time field names, and text and JSON would drift again.

**Text shape is `id  subject  state  detail`, columns padded to the widest cell.**
Examples:
```
a1b2c3  /home/x/docs -> docs     2 hooks        tags: work
a1b2c3  /home/x/docs -> docs     local changed  push
42e3839a  drive (drive)          metadata: yes
```
Padding is computed on the plain text, styles applied after, so ANSI codes do
not break alignment. Colors stay as today (state word colored, id dim).

**Short ids are a text-only concern of the renderer.** `Row` carries the full
id and the text renderer prints its first 8 characters. No collision logic: ids
are random UUID v4 (122 random bits), so two ids sharing 8 hex characters is
about 3 in 10 million for 50 paths, and the width stays the same run to run.
Should it happen anyway, the user gets the ambiguity error below, not a wrong
path. JSON never goes through the shortening.

**Prefix resolution lives in `Registry`** (`resolve_path_id`,
`resolve_remote_id`), one function over the id list: exact match, else the
unique prefix of at least 4 characters, else an error (ambiguous with the
candidates, not found, too short). It is called once where the CLI receives an
id (`--path-id`, `sync path`, and the other id arguments), so the engine and
every `p.id == path_id` lookup stay on full ids. The same call is what the
future chaining change will use for ids read from stdin.

**Id generation stays UUID v4.** v7 puts a millisecond timestamp in the first
48 bits, so the first 8 hex characters are the top of that timestamp: they
repeat for every id created within about 65 seconds, which would make the
shortened id useless as a prefix. No migration of existing ids is needed.

**`--output` is a `GlobalParameters` field** (`clap::ValueEnum`, `global = true`,
default `text`), read from `context.global.output`. The TUI never sets it, so it
keeps `text`.

**Empty results.** The handler logs the notice with `log_warn!` (stderr) and
still calls `print` with an empty slice: text prints nothing, JSON prints `[]`.
`remote list` loses its raw `println!` warning.

**`sync status` values** come from `PathStatus` through a `fn as_str` and
`fn action`, kept next to the enum in `engine/status.rs`. The text labels
(`local changed`) stay for humans; JSON uses the snake_case value. Both come from the
same match so they cannot disagree.

**`remote ls`** prints rclone entries as is in text and as a string array in
JSON; it has no id column because entries are not registry records. This is the
one documented exception to the shared shape.

## Risks / Trade-offs

- **BREAKING text shape** for five commands → documented in README and the
  proposal; `--output json` is the stable interface.
- **Wide id column** for remotes (UUID) pushes alignment right → accepted;
  alignment is per command, not global.
- **JSON field names become API** → fixed in the spec; changing them later is
  a breaking change.
