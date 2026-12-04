# Proposal

## Why

Transfers (`sync path`, batch `sync`) show rclone's own `--progress` display,
which is drawn by rclone and cannot match the counter and spinners the rest of the
CLI now uses. rclone can report the same numbers as JSON (`--use-json-log --stats
1s --stats-log-level NOTICE` prints a line with `stats.bytes`, `totalBytes`,
`speed`, `eta`, `transfers` and `errors`), so the CLI can draw a bar of its own.
That output is rclone's to change, so it is only used when it is verified to work,
and rclone's own display stays as the fallback.

## What Changes

- Before the first transfer of a run, rcloud checks that this rclone gives usable
  progress: it copies a tiny temporary file between two temporary directories with
  the JSON stats flags and requires a stats line whose `bytes` and `totalBytes`
  are numbers. The result is remembered for the rest of the run.
- When the check passes and an indicator may be drawn (stderr is a terminal and no
  `-v`), the transfer runs with the JSON stats flags instead of `--progress`, and
  rcloud draws a bytes bar from the stats lines: bytes done out of total, speed
  and ETA.
- When the check fails, or an indicator may not be drawn (pipe, cron, CI, `-v`),
  the transfer runs exactly as today: `--progress` with rclone's output inherited.
- While a bar is shown, the lines rclone logs at warning and error level are shown
  as normal log lines on stderr, so rclone's errors are not lost; a line that is
  not a stats line is never swallowed.
- Nothing changes for the data commands or their output.

## Capabilities

### New Capabilities
- `transfer-progress`: how a transfer shows its progress and when it falls back
  to rclone's own output.

### Modified Capabilities
- `progress-indicator`: the requirement that transfers show only rclone's own
  progress becomes "transfers show our bar when rclone's progress can be read,
  rclone's own otherwise".

## Impact

- `src/rclone/mod.rs`: the transfer flags and the way the process is spawned
  (stderr is read when the bar is used); the one-time check.
- `src/ports/mod.rs`: a small way for the runner to report progress to the CLI
  without the engine knowing.
- `src/cli/progress.rs`: a bytes bar.
- No new dependencies (`indicatif`, `serde_json` are already used).
- Tests with a fake rclone script that prints captured JSON lines, plus the real
  rclone when it is installed.

## Assumptions

- The flags and stats fields were checked on rclone v1.76.0. Other versions are
  not listed anywhere: the one-time check decides, so a rclone that does not give
  the lines simply gets the current behavior.
- `totalBytes` can grow while rclone is still listing, so the bar's length is
  updated on every stats line.
- Only transfers through the existing `transfer` operation are covered; the silent
  `copy` used elsewhere keeps no progress.
