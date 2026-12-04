## 1. Output module

- [x] 1.1 Add `Output` (`text`, `json`, `ValueEnum`) and the global `--output` flag to `GlobalParameters` in `src/cli/parser.rs`, default `text`
- [x] 1.2 Create `src/cli/output/` with the `Row` type, the `Record` trait (`Serialize`, `row`, `entries`) and `print(format, &[R])`: text renders aligned columns with entries indented two spaces, json renders `serde_json::to_writer_pretty`
- [x] 1.3 Text renderer prints the first 8 characters of the id; unit tests for a normal id and an id shorter than 8
- [x] 1.4 Unit tests for the renderer: column alignment with styled cells, nested entries, empty slice gives nothing in text and `[]` in json

## 2. Id resolution

- [x] 2.1 Add `resolve_path_id` and `resolve_remote_id` to `Registry`: exact match wins, else unique prefix of at least 4 characters, else too-short, ambiguous (listing candidates) or not-found errors; unit tests for each case
- [x] 2.2 Resolve every id option and argument once at the command boundary (`--path-id` on `sync`, `sync status`, `sync diff`, `sync path <PATH_ID>`, and the other path and remote id arguments found with `grep`), so handlers receive full ids

## 3. Migrate the data commands

- [x] 3.1 `path list`: record with `id`, `local_path`, `remote_path`, `remote_id`, `hooks`, `tags`; text shows the id first
- [x] 3.2 `remote list`: record with `id`, `name`, `provider`, `metadata`; remove the raw stdout warning and use `log_warn!`
- [x] 3.3 `sync status`: record with `id`, `local_path`, `remote_path`, `status`, `action`, `error`; add `as_str` and `action` on `PathStatus` in `src/engine/status.rs` and use them for both renderers
- [x] 3.4 `sync diff`: record with `id`, `local_path`, `baseline`, `error`, `changes[{kind,file}]`
- [x] 3.5 `path metadata`: record with `id`, `remote_path`, `metadata` object; keep the `--all` filtering
- [x] 3.6 `remote ls`: print entries through the renderer as a string array in json; text unchanged

## 4. Verify and document

- [x] 4.1 Integration tests under `tests/` for `--output json` of each command: stdout parses as JSON and carries the fixed field names; empty case prints `[]` with the notice on stderr
- [x] 4.2 Test that `--output yaml` is rejected and that a piped text run has no ANSI codes
- [x] 4.3 Update `README.md`: `--output`, short ids in text (full id in json), prefixes accepted by id options, the stdout/stderr rule, the new text shape and the JSON fields
- [x] 4.4 `cargo build`, `cargo clippy` and `cargo test` pass
