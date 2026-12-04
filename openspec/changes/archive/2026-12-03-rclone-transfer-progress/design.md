## Context

`ProcessRcloneRunner::transfer` runs `rclone copy|copyto` with `--progress
--checksum --transfers=8 --checkers=16` and inherits stdio, so rclone draws its own
display (and a437449 inherits stdio on purpose, to avoid a hang when a captured
pipe fills). Run against rclone v1.76.0, `--use-json-log --stats 1s
--stats-log-level NOTICE` prints on stderr one JSON object per second, with `time`,
`level`, `msg`, `source` and a `stats` object holding `bytes`, `totalBytes`,
`speed`, `eta`, `transfers`, `totalTransfers`, `checks`, `errors`. Without
`--stats-log-level NOTICE` the stats lines are not printed, and errors arrive as
JSON lines with `level` `error` and a `msg`. A 4 KiB copy printed one stats line in
about 46 ms, a 1 MiB copy limited to 4 MB/s printed three.

## Goals / Non-Goals

**Goals:**
- A bytes bar of our own when, and only when, rclone's progress is verified.
- The current behavior untouched everywhere else.

**Non-Goals:**
- Reading anything but the stats of a transfer (no per-file view).
- Changing the silent `copy` or the data commands.
- Maintaining a table of rclone versions.

## Decisions

**Verify by trying, not by version.** On the first transfer of a run the runner
copies a tiny file between two temporary directories with the JSON stats flags and
requires one stats line with numeric `bytes` and `totalBytes`; the result lives in
a `OnceLock` of the runner. It costs tens of milliseconds, needs no network and no
list of versions, and a rclone that changes or drops the lines fails the check and
gets the old behavior. A rclone that is missing makes the check fail too and the
transfer then fails as it does today.

**The decision is made before launching rclone.** Deciding mid-run would mean
abandoning a half-started transfer. The bar is used when the check passed and the
indicator may be drawn (`progress::enabled`); in every other case `transfer` builds
exactly the current command, so the old behavior is the same code path, not a
reimplementation.

**Bar mode spawns rclone with stderr piped and a reader that never blocks it.** The
flags are the current ones with `--progress` replaced by `--use-json-log --stats 1s
--stats-log-level NOTICE`; stdout stays inherited. A thread reads stderr line by
line (draining it continuously, so rclone cannot stall on a full pipe) and for each
line: a JSON object with `stats` updates the bar; an `error` or `warning` level
object is logged with the message; anything else is written to stderr as it came.
The bar's total is set from `totalBytes` on every line, because it can grow while
rclone is still listing.

**The runner reports progress through a small port, not the engine.** A
`TransferObserver` (whether a bar may be drawn now, and a per-transfer progress to update that ends when dropped) lives in `ports`; the runner is
built with an optional observer from the composition root in `run.rs`, and the CLI
side implements it over a new `Progress::bytes` in `src/cli/progress.rs`. The engine
and its mocks do not change. Alternative considered: a callback parameter on
`transfer`. Rejected: it changes the signature the engine and every mock use for a
concern only the process runner has.

**One bar per transfer.** A batch runs transfers one after the other, so each
creates its bar, drops it when its transfer ends, and rclone's errors keep going to
the log.

## Risks / Trade-offs

- **rclone changes the stats format** → the check fails and the old behavior is
  used; a change that appears after the check passed shows as a bar that does not
  advance, and every unreadable line is still written to stderr.
- **A hang from an unread pipe** → the reader thread drains stderr for the whole
  life of the process and is joined after rclone exits.
- **The check runs a real rclone** → local to local, in a temporary directory that
  is removed afterwards; skipped for transfers that will not draw a bar.
