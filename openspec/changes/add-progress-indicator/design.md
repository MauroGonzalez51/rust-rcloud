## Context

`rclone` calls that capture their output (`.output()` in `src/rclone/mod.rs`) run
silently: lookups in `sync status`, `lsjson` in `path metadata` and `remote ls`,
and `features` in `remote add`, `remote update` and, once per remote, `sync path`.
Transfers inherit stdout and already show rclone's `--progress`. Measured: one
`lsjson` against Drive takes 1.5 s, the same as `sync status` on one path; seven
paths take 6.5 s. The logger (`src/utils/logger.rs`) prints Warn and Error with
`eprintln!` and everything else with `println!`, and skips printing while the
terminal is in raw mode. `inquire` fails with `InquireError::NotTTY` when there is
no terminal.

## Goals / Non-Goals

**Goals:**
- A sign of life during the silent waits, without touching stdout or pipes.
- stdout carries only data at every verbosity.
- A prompt that cannot run says what to pass.

**Non-Goals:**
- Speeding up rclone or the parallel lookups.
- Changing transfer progress.
- Giving `configure` and other non-data commands clean stdout.

## Decisions

**`indicatif`, added with `cargo add`.** It draws spinners and counters, hides
itself when its target is not a terminal, and is safe to update from the rayon
threads of `sync status` (`ProgressBar` is a cheap clone over shared state). Doing
it by hand needs a refresh thread and line clearing that it already solves.

**One small module, `src/cli/progress.rs`.** `Progress::spinner(context, text)` and
`Progress::counter(context, total, text)` return a guard; dropping it clears the
line. Both build a hidden indicator when `context.global.verbose > 0`, when the
terminal is in raw mode (same rule as the logger), or when stderr is not a
terminal; the draw target is stderr. Handlers create the guard around the wait:
the indicator is not inside the `RcloneRunner`, because the parallel lookups would
each draw their own and fight.

**`sync status` counter.** `Progress::counter` is created with the number of paths
and `inc(1)` is called inside the `par_iter` closure after each lookup; the counter
is dropped before printing so the output starts on a clean line. The
`ensure_features` pass before the parallel part is covered by a spinner.

**Logger to stderr.** The `println!` in `Logger::log` becomes `eprintln!`; the
level filtering and the file log do not change. This also keeps the indicator and
the log lines on the same stream.

**NotTTY becomes an actionable error at the pickers.** The pickers that open a
selection (`select::resolve_paths`, `path::Prompt::path_config`) map
`InquireError::NotTTY` to an error whose text names the option to pass. They act on
the real cause, not on a guess about stdin or stderr, so a pipe plus a terminal
(which works) is unaffected. Each caller passes the hint text for its own options.

## Risks / Trade-offs

- **Spinner garbling in the TUI** → drawn only when the terminal is not in raw
  mode; checked by running a command from the TUI.
- **Log lines moving to stderr** changes where `-v` output lands for people who
  captured stdout → intended; it was the cause of corrupted JSON.
- **New dependency** → one well-known crate; its cost is the build time of
  `indicatif` and its deps (`console` is already used).
