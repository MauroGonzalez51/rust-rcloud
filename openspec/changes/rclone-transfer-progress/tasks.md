## 1. Reading rclone's progress

- [x] 1.1 In `src/rclone/`, add a parser for one stderr line of `--use-json-log` output: a stats line (numeric `bytes` and `totalBytes`; speed and ETA are computed by the bar from them), a log line with level and message, or a line that is neither; unit tests with lines captured from rclone v1.76.0
- [x] 1.2 Add the one-time check to `ProcessRcloneRunner`: copy a tiny file between two temporary directories with the JSON stats flags, require a stats line with numeric `bytes` and `totalBytes`, keep the result in a `OnceLock`, remove the temporary directories

## 2. The bar

- [x] 2.1 Add the `TransferObserver` port (update with the stats, finish) and let `ProcessRcloneRunner` be built with an optional observer from the composition root in `src/cli/run.rs`
- [x] 2.2 Add `Progress::bytes` to `src/cli/progress.rs`: bytes done out of total, speed and ETA, with the same visibility rule as the other indicators, the total updated on every stats line
- [x] 2.3 In `transfer`, use the bar mode only when the check passed and an indicator may be drawn: replace `--progress` by `--use-json-log --stats 1s --stats-log-level NOTICE`, pipe stderr, drain it in a reader thread that updates the observer, logs warning and error lines and writes any other line to stderr, and join the thread after rclone exits
- [x] 2.4 In every other case build the current command unchanged (`--progress`, inherited stdio)

## 3. Verify and document

- [x] 3.1 Tests with a fake rclone script that prints captured JSON lines: the bar mode receives the updates and the final total; an error line is logged and the transfer fails; unparseable output is passed through
- [x] 3.2 Test that a fake rclone with no stats lines fails the check and a transfer then uses `--progress` with inherited stdio
- [x] 3.3 Test with the real rclone when it is installed: the check passes and a local to local transfer reports bytes
- [x] 3.4 Run a push and a pull in a terminal to see the bar advance and disappear, and with `-v` and with `2>` redirected to see rclone's own output unchanged (run against a local rclone remote in a pty: push and pull draw the bar, the bar clears before the next log line, `-v` and a redirected stderr keep rclone's own display; the TUI was not driven by hand)
- [x] 3.5 Update `docs/OUTPUT.md` and `docs/COMMANDS.md` on transfer progress and the fallback
- [x] 3.6 `cargo build`, `cargo clippy --all-targets` and `cargo test` pass
