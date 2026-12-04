## 1. Stdin ids

- [x] 1.1 In `src/cli/run.rs`, extend `resolve_paths` to replace a `-` value by the whitespace-separated ids read from stdin (read once, however many `-`), resolve each through `Registry::resolve_path_id`, and report whether stdin was used
- [x] 1.2 When stdin was used, the expanded list is empty and no `--tags` was given, log a warning and return before the handler for `sync`, `sync status` and `sync diff`
- [x] 1.3 Unit tests for the expansion: tokens split on any whitespace, `-` mixed with literal ids, several `-` read once, empty input

## 2. Batch sync

- [x] 2.1 At the top of `sync_all`, fail before syncing anything when stderr is not a terminal, with an error that names `sync path <ID> --direction`
- [x] 2.2 Count failed paths in `sync_all` and return an error stating how many failed when the count is above zero, also when the user declines to continue

## 3. Verify and document

- [x] 3.1 Integration tests against the binary: ids piped to `sync status --path-id -` and `sync diff --path-id -` (prefix and full id), empty stdin is a successful no-op with the notice on stderr and no prompt, an unknown id from stdin fails before anything runs
- [x] 3.2 Integration test: `sync --path-id <ID>` without a terminal fails with the `sync path ... --direction` hint and syncs nothing
- [x] 3.3 Test the failed-path exit code of `sync_all` with a path that fails
- [x] 3.4 Document `--path-id -` and the `jq` example in `docs/OUTPUT.md` and `docs/COMMANDS.md`
- [x] 3.5 `cargo build`, `cargo clippy --all-targets` and `cargo test` pass
