# Proposal

## Why

Several commands wait on `rclone` with no sign of life: `sync status` took 6.5 s
on 7 paths and read as hung (one call to Drive alone takes 1.5 s). Separately,
the logger writes Success, Info, Debug and Trace to stdout, so `--output json`
with `-v` prints `[ DEBUG ] ...` lines in front of the JSON, and a selection
prompt with no terminal fails with `The input device is not a TTY`, which says
nothing about what to pass instead.

## What Changes

- A progress indicator for the waits that are silent today: `sync status` shows a
  counter (`Checking paths 3/7`) that advances as each path finishes; `path
  metadata`, `remote ls`, the one-time feature detection in `sync path` and the
  detection in `remote add` and `remote update` show a spinner with a short text.
- It is drawn on stderr only, only when stderr is a terminal, and is hidden with
  `-v` so the logs win. In a pipe, cron or CI nothing is drawn.
- Transfers (`sync path`, batch `sync`) are unchanged: rclone's own `--progress`
  already shows them.
- The logger writes every level to stderr. stdout carries only data.
- A selection prompt that needs a terminal and finds none fails with a message
  that says what to pass (`--path-id`, `--tags`, `--id`), not `The input device is
  not a TTY`. `sync status` and `sync diff` keep their multi-select.

## Capabilities

### New Capabilities
- `progress-indicator`: when and where waiting on rclone is shown.

### Modified Capabilities
- `cli-output`: the logger never writes to stdout, and a prompt without a terminal
  fails with an actionable message.

## Impact

- New dependency `indicatif` (added with `cargo add`).
- `src/utils/logger.rs`: `println!` becomes `eprintln!` for the non-error levels.
- New `src/cli/progress.rs`, used by the handlers of `sync status`, `path
  metadata`, `remote ls`, `sync path`, `remote add` and `remote update`.
- `src/prompts/`: the pickers turn the terminal-missing error into the actionable
  message.
- `docs/OUTPUT.md`: stdout is data only, logs go to stderr at every level.
- `--output` has no short form and none is added.

## Assumptions

- The wait inside `sync status` is rclone's: one lookup takes as long as running
  `rclone lsjson` by hand, so there is nothing to speed up here. That seven
  parallel lookups take 6.5 s rather than 1.5 s is not investigated by this change.
- The spinner follows the same rule as the logger for the interactive TUI: nothing
  is drawn while the terminal is in raw mode.
- `configure` and other commands that print their own messages to stdout are not
  data commands and are left alone.
