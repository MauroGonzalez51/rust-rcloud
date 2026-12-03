# Tasks

`decouple-sync-engine` is applied. Rule for every group: `cargo test` and
`cargo clippy --all-targets` stay green and no existing test changes its
assertions or setup (only import paths may change, if at all).

## 1. Marker declares its layout

- [ ] 1.1 Run the full suite once as the baseline. Verify `PayloadShape`, `engine::state` and the engine running against `MockRcloneRunner` are as the design describes
- [ ] 1.2 Give the tree variant of `PayloadShape` a payload id (`zip-files`, `zip-pool`) set by the hook's shape effect, and write it as `rcloud-payload` in the marker. `Files` writes `zip-files`. Verify shape and marker tests: the key is written, and a marker without it reads as `zip-files`
- [ ] 1.3 Compare the marker's payload id with the configured one before moving data. Pull fails on a mismatch naming both values. Push fails unless `--force`, and with it leaves unrecorded objects alone. Verify mock-runner tests for each scenario of the spec's "remote declares its layout", including that nothing was transferred on failure and a legacy marker does not block `Files`
- [ ] 1.4 Document the marker keys in `docs/`. Verify the key names match the code

## 2. One path per remote directory

- [ ] 2.1 Add the check over the registry: same remote, remote location equal, containing or contained. Run it from `path add` and `path edit`. Verify unit tests for equal, parent, child, different remote and unrelated sibling, and that the registry is unchanged on rejection
- [ ] 2.2 Warn once per push when a loaded registry breaks the rule, naming the other path. Verify an old registry with a shared directory still loads and the warning appears

## 3. Engine plumbing for hook outcomes

- [ ] 3.1 Add the per-file hashes and sizes (from the engine's scan, push only) and `PayloadOutcome { state, remove }` to `HookContext`. Verify with unit tests that `with_path` preserves both
- [ ] 3.2 Make push upload in phases when a hook reported an outcome: `state::attach` does not write the marker into the output directory; phase 1 uploads the shards; `remove` is deleted; phase 2 uploads the marker from a temporary directory, merged with `state`. Skip the manifest-based mirror deletion in that case. Verify mock-runner tests: call order is transfer, delete_file, transfer; a failing first transfer never writes the marker; a failing marker transfer leaves a state the next push repeats safely; the manifest deletion does not run
- [ ] 3.3 Document the outcome mechanism in `docs/HOOKS.md`. Verify the example in the doc compiles as written

## 4. Layout, shard setting and shape

- [ ] 4.1 Add `ZipLayout::Pool` and `Shards { Auto, Count(u32) }` with the hand-written serde (`16` or `"auto"`, default `Auto`). Verify unit tests: a registry without the field loads, `16` and `"auto"` round-trip, 0 and 1025 are rejected
- [ ] 4.2 Add the prompt: recommended count (`ceil(size / 32 MiB)`, power of two, 4 to 64) shown next to `Auto`, and a fixed count input. Verify unit tests for the recommendation at several sizes and for each answer
- [ ] 4.3 Add the Pool effect to the payload shape (tree of shard archives, name without `.zip`, id `zip-pool`, suffix chain with Encryption). Verify shape tests: Pool alone, Pool then Encryption, remote name equal on push and pull
- [ ] 4.4 Show the layout and setting in the hook's display and in `path edit`'s summary, and warn there when the setting or layout changes. Verify with a pty run on an isolated registry that the summary and the warning appear
- [ ] 4.5 Document the layout and its trade-offs in `README.md` (a three-way comparison of Archive, Files and Pool, and how `Auto` decides). Verify every command in the text exists in `--help`

## 5. Assignment, planning and building

- [ ] 5.1 Implement the path-to-shard assignment. Verify unit tests: stable across runs, `\` and `/` give the same shard, N = 1 puts everything in shard 0, and 10,000 generated paths spread within a sane tolerance over 16 shards
- [ ] 5.2 Implement the pure planner: digests per shard with exclusions applied, changed set (digest differs, count differs, forced, object missing), and the removal list. Verify one unit test per scenario of the spec's incremental push, count change, exclusion and mirror requirements
- [ ] 5.3 Implement the deterministic streaming zip builder (sorted entries, epoch mtime, fixed permissions, zstd, one source file in memory at a time). Verify tests: identical bytes on two builds and in any input order, round trip, and a 200 MiB source builds with a peak memory far below its size (measure and record it)

## 6. Automatic shard count

- [ ] 6.1 Implement the pure resolver: no history uses the recommended count; with history estimate the bytes each candidate (4 to 64) would upload for the changed sample, and switch only when `saving * 5 > total`. Verify unit tests: first push, empty sample keeps N, one noisy push does not switch, a repeatable small-change pattern switches, a fixed count never switches
- [ ] 6.2 Take the sample from the previous local manifest and the scan, and the current count from `rcloud-shards`. Confirm whether the manifest carries sizes and, if not, take them from the scan. Verify a test with a missing manifest and a missing marker
- [ ] 6.3 Log every switch with the old and new count and the estimated saving. Verify the line appears in a mock-runner test

## 7. Push

- [ ] 7.1 Implement the Pool hook's `acquire` (read the marker and the listing, resolve the count) and `transform` (build only changed shards, report the outcome). Verify mock-runner tests for: first push, one changed file builds one shard, nothing changed builds none, missing shard rebuilt, count change rebuilds all and removes old ones
- [ ] 7.2 Reject a file source before anything is uploaded and honor `--force` by rebuilding every shard. Verify tests for both, and that nothing was transferred in the first
- [ ] 7.3 Log the size of each shard built. Verify the line appears at `-v` in a mock-runner test or a manual run

## 8. Pull

- [ ] 8.1 Restore shards into the tree, skipping the marker. Verify a round-trip test with nested directories, an empty file, and names with spaces and non-ASCII characters
- [ ] 8.2 Fail without touching local data when the directory holds entries but no shard archive and there is no marker. Verify a test that `--clean` leaves the local directory intact

## 9. Verification on a real remote

- [ ] 9.1 With an isolated config and a scratch folder on the remote, run the spec's scenarios: first push, one changed file uploads one shard plus the marker (check `ModTime`), nothing changed uploads nothing, a deleted shard is rebuilt with `--force`, round trip by hash, last file of a shard removed, foreign object kept, count reduced, exclusion added, file source rejected, layout mismatch on pull and on push (with and without `--force`), legacy `Files` marker, shared directory rejected, and Encryption with one changed file. Verify each against the spec's scenarios and purge the scratch folder, confirming nothing is left including the trash
- [ ] 9.2 Measure Pool (fixed and `Auto`) against `Files` and `Archive` on a copy of a real world (about 700 MiB): bytes uploaded after a typical play session, first push time, and object count. Verify the numbers are recorded in `docs/` or the README comparison
