# Proposal

## Why

Every read command of the CLI prints its own shape: `path list` leads with an
index and has no id, `remote list` shows the id inside parentheses, `sync status`
leads with a status word, and `remote list` writes its empty-state warning to
stdout. Nothing is machine-readable, so commands that only print data cannot
feed commands that take data. A stable, shared output contract is the first step
toward chaining commands; chaining itself is out of scope here.

## What Changes

- One output contract for every command that prints data: `path list`,
  `remote list`, `remote ls`, `sync status`, `sync diff` and `path metadata`.
  Each command builds records and a shared renderer prints them, so the
  commands stop owning their format.
- One shared text shape: the record id comes first, then what the record is
  about, then its state and details, in aligned columns, the same order in every
  command.
- New global flag `--output <text|json>` (default `text`). `json` prints one
  array of objects with stable field names to stdout and nothing else.
- stdout carries only data; stderr carries logs, warnings, errors and prompts.
  `remote list` stops writing its warning to stdout.
- Ids are UUIDs. In `text` output they are shown as their first 8 characters,
  like a short git hash; `json` always carries the full id.
- Every option or argument that takes a path or remote id (`--path-id`,
  `sync path <PATH_ID>`, ...) also accepts a unique prefix of at least 4
  characters, so the id shown in `text` can be pasted back. An ambiguous prefix
  is an error listing its candidates, as in git.
- With no results, `json` prints `[]` and the notice goes to stderr.
- `path list` shows the path id, so it can be referenced from other commands.
- **BREAKING**: the `text` lines of `path list`, `remote list`, `sync status`,
  `sync diff` and `path metadata` change shape (id first, columns aligned).
  Scripts that parse the old text must move to `--output json`.

## Capabilities

### New Capabilities
- `cli-output`: stdout/stderr split, the global `--output` flag, the shared text
  record shape, short ids, and the JSON shape of each data command.
- `id-resolution`: how a short id or prefix given on the command line resolves
  to a full path or remote id.

### Modified Capabilities

## Impact

- `src/cli/parser.rs`: `GlobalParameters` gains `output`.
- New output module (records, text and JSON renderers) used by the six handlers
  listed above; `src/utils/logger.rs` unchanged.
- `serde_json` is already a dependency; no new dependencies.
- `README.md`: document `--output` and the new text shape.
- The TUI calls the same handlers and keeps the default `text` output.
