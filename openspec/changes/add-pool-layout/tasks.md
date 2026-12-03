# Tasks

Prerequisite: `decouple-sync-engine` is applied. Rule for every group:
`cargo test` and `cargo clippy --all-targets` stay green and no existing test
changes its assertions or setup (only import paths may change, if at all).

## 1. Engine plumbing for hook outcomes

- [ ] 1.1 Verify the prerequisite is applied: `PayloadShape`, `engine::state` and an engine that runs against `MockRcloneRunner` exist. Verify by running the full suite once as the baseline
- [ ] 1.2 Add the per-file hashes (from the engine's scan, push only) and a `PayloadOutcome { state, remove }` to `HookContext`. Verify with unit tests that `with_path` preserves both
- [ ] 1.3 Make the engine's push upload in two phases when a hook reported an outcome: the output directory without the marker, then delete `remove`, then the marker merged with `state`. Verify with mock-runner tests that the recorded call order is transfer, delete_file, transfer, and that a failing first transfer never writes the marker
- [ ] 1.4 Document the outcome mechanism in `docs/HOOKS.md`. Verify the example in the doc compiles as written

## 2. Layout, configuration and shape

- [ ] 2.1 Add `ZipLayout::Pool` and the optional `pools` field with a serde default, and the prompt (count 1 to 1024, default 16, help suggesting N from the size). Verify unit tests: a registry without the field loads, a count of 0 or 1025 is rejected, 16 is the default
- [ ] 2.2 Add the Pool effect to the payload shape (tree of pool archives, name without `.zip`, suffix chain with Encryption). Verify shape tests: Pool alone, Pool then Encryption, remote name equal on push and pull
- [ ] 2.3 Show the layout and count in the hook's display and in `path edit`'s summary, and warn there when the count or layout changes. Verify with a pty run on an isolated registry that the summary and the warning appear
- [ ] 2.4 Document the layout and its trade-offs in `README.md` (a three-way comparison of Archive, Files and Pool). Verify every command in the text exists in `--help`

## 3. Assignment, planning and building

- [ ] 3.1 Implement the path-to-pool assignment. Verify unit tests: stable across runs, `\` and `/` give the same pool, N = 1 puts everything in pool 0, and 10,000 generated paths spread within a sane tolerance over 16 pools
- [ ] 3.2 Implement the pure planner: digests per pool with exclusions applied, changed set (digest differs, count differs, forced, object missing), and the removal list. Verify one unit test per scenario of the spec's incremental push, repartition, exclusion and mirror requirements
- [ ] 3.3 Implement the deterministic streaming zip builder (sorted entries, epoch mtime, fixed permissions, zstd, one source file in memory at a time). Verify tests: identical bytes on two builds and in any input order, round trip, and a 200 MiB source builds with a peak memory far below its size (measure and record it)

## 4. Push

- [ ] 4.1 Implement the Pool hook's `acquire` (read the marker and the listing) and `transform` (build only changed pools, report the outcome). Verify mock-runner tests for: first push, one changed file builds one pool, nothing changed builds none, missing pool rebuilt, count change rebuilds all and removes old ones
- [ ] 4.2 Reject a file source before anything is uploaded and honor `--force` by rebuilding every pool. Verify tests for both, and that nothing was transferred in the first
- [ ] 4.3 Log the size of each pool built. Verify the line appears at `-v` in a mock-runner test or a manual run

## 5. Pull

- [ ] 5.1 Restore pools into the tree, skipping the marker. Verify a round-trip test with nested directories, an empty file, and names with spaces and non-ASCII characters
- [ ] 5.2 Fail without touching local data when the directory holds entries but no pool archive. Verify a test that `--clean` leaves the local directory intact

## 6. Verification on a real remote

- [ ] 6.1 With an isolated config and a scratch folder on the remote, run the spec's scenarios: first push, one changed file uploads one pool plus the marker (check `ModTime`), nothing changed uploads nothing, a deleted pool is rebuilt with `--force`, round trip by hash, last file of a pool removed, foreign object kept, count reduced, exclusion added, file source rejected, layout-mismatch pull keeps local data, and Encryption with one changed file. Verify each against the spec's scenarios and purge the scratch folder, confirming nothing is left including the trash
- [ ] 6.2 Measure Pool against `Files` and `Archive` on a copy of a real world (about 700 MiB): bytes uploaded after a typical play session, first push time, and object count. Verify the numbers are recorded in `docs/` or the README comparison
