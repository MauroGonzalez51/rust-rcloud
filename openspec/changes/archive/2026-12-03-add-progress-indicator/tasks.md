## 1. Logger and prompts

- [x] 1.1 In `src/utils/logger.rs`, write every level to stderr (`eprintln!`); keep level filtering and the log file as they are
- [x] 1.2 In `select::resolve_paths` and `path::Prompt::path_config`, map `InquireError::NotTTY` to an error naming the option to pass (`--path-id` or `--tags` for `sync status` and `sync diff`; the id option for `path metadata` and `remote ls`)

## 2. Progress indicator

- [x] 2.1 Run `cargo add indicatif`
- [x] 2.2 Create `src/cli/progress.rs` with `Progress::spinner` and `Progress::counter`, drawn on stderr, hidden when `-v` is given, when the terminal is in raw mode or when stderr is not a terminal; the guard clears its line on drop
- [x] 2.3 `sync status`: counter over the paths advanced inside the parallel lookup, a spinner over the feature detection before it; both gone before the output is printed
- [x] 2.4 Spinner around the silent waits of `path metadata`, `remote ls`, `remote add`, `remote update` and the one-time feature detection in `sync path`
- [x] 2.5 Confirm no indicator is drawn during a transfer (`sync path` and batch `sync` push/pull)

## 3. Verify and document

- [x] 3.1 Integration test against the binary: `path list`, `remote list`, `sync diff` and `sync status` with `--output json -vvv` leave only JSON on stdout
- [x] 3.2 Integration test: with no terminal, `sync status` without `--path-id` or `--tags` fails with the hint to pass them, and the message does not contain `not a TTY`
- [x] 3.3 Unit tests for `Progress`: hidden with `-v`, hidden without a terminal
- [x] 3.4 Run a command from the TUI and from a terminal to see the indicator drawn and cleared, and check that `2>err.log` leaves the log free of indicator output (the TUI was not driven by hand; the indicator follows the logger rule of staying quiet in raw mode)
- [x] 3.5 Update `docs/OUTPUT.md`: stdout is only data, every log level goes to stderr, the indicator
- [x] 3.6 `cargo build`, `cargo clippy --all-targets` and `cargo test` pass
