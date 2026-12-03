# Tasks

Rule for every group: `cargo test` and `cargo clippy --all-targets` stay green,
and the test-invariance gate holds: for every existing file under `tests/`
except `tests/support/`, the file with its `use` declarations and `rcloud::`
module-path prefixes normalized away equals the one at `<base>`
(design.md, Decision 10). `<base>` is
`27f5dae3acc238cd2a128e81506f7ebf51a170af`.

## 1. Baseline and safety nets

- [ ] 1.1 Build the binary at `<base>` into a scratch path as the baseline and verify `--version` runs from there
- [ ] 1.2 Write the test-invariance gate as a script in the scratchpad, not committed. Verify it passes on an unmodified tree, and fails when an assertion in any existing test is changed temporarily
- [ ] 1.3 Write the remote scenario runner in the scratchpad, not committed (isolated `XDG_CONFIG_HOME`, scratch folder on the real remote, pty-driven prompts). Cover: Archive, Files, Files + Encryption, plain directory, metadata-only change with `-F`, deletion-only push, layout-mismatch pulls. Verify it runs end to end with the baseline binary and records the `rclone lsf -R` listing and the marker contents per scenario, and that the scratch folder is purged afterwards

## 2. Injection at the engine boundary

- [ ] 2.1 Make the manifest and registry locations injectable (a storage directory carried with the engine dependencies) so engine tests never touch the real config directory. Verify a test run with `HOME` and `XDG_CONFIG_HOME` pointed at an empty directory leaves it empty
- [ ] 2.2 Pass the runner, password provider and a `MetadataResolver` into `push`, `pull` and the `status` / `path metadata` handlers from the single composition root in `cli::run`; remove `HookDependencies::production` from inside `push`/`pull`. Verify `grep -rn "HookDependencies::production" src` matches only the composition root and the gate holds
- [ ] 2.3 Document the composition root in `docs/ARCHITECTURE.md`. Verify the described call path matches `cli::run`

## 3. Characterization tests (new files only)

- [ ] 3.1 Add push tests with the mock runner: first push (transfer source/destination, hash and `remote_filename` stored, manifest saved), unchanged-hash skip, `--force`, metadata attached to the object, per-file layout writes the marker and sends no per-object metadata. Verify they pass against current behavior
- [ ] 3.2 Add pull tests: download destination, `Files` layout download subdirectory, marker removed before the hooks, hash-match shortcut via the marker, layout-mismatch errors. Verify they pass against current behavior
- [ ] 3.3 Add mirror-deletion tests for plain directories and `Files`, and the `Files` + `Encryption` case marked `#[ignore = "known bug: fixed in 4.4"]`. Verify the ignored test fails when run with `--ignored` on the current code

## 4. Payload shape

- [ ] 4.1 Add `PayloadShape`, `PayloadKind`, `StateLocation` and `Hook::shape` (default identity), implemented for Zip (both layouts), Encryption and Backup. Verify new unit tests reproduce every row of the table in design.md
- [ ] 4.2 Make `compute_remote_filename`, `resolve_remote_filename` and `files_layout` thin functions over the shape, signatures unchanged. Verify the existing `remote_filename_test` and `hook_config_test` pass and the gate holds
- [ ] 4.3 Replace the engine's own layout decisions in `push`, `pull` and `marker` with shape queries. Verify `grep -rn "HookConfig::Zip\|ZipLayout\|Hooks::Zip" src/cli src/engine` has no hits outside the compatibility functions
- [ ] 4.4 Derive the mirror-deletion suffix from the shape and un-ignore the `Files` + `Encryption` test. Verify it passes and no existing test changed
- [ ] 4.5 Document `Hook::shape` in `docs/HOOKS.md`, including how a new hook declares its effect. Verify the example in the doc compiles as written

## 5. State access and remote location

- [ ] 5.1 Add `engine::state` (read and write rcloud state through the shape's location) and migrate push, pull, status and `path metadata`; keep the module at `engine::marker`. Verify the existing `marker_test` passes and the gate holds
- [ ] 5.2 Add `RemoteLocation::of` and use it in push (replacing the hand-built `remote_dest`), pull, status and `path metadata`. Verify a unit test asserts push and pull resolve the same location for each shape

## 6. Layers

- [ ] 6.1 Create `ports` (`RcloneRunner`, `PasswordProvider`, `MetadataResolver`), `rclone` (`ProcessRcloneRunner`) and `prompts` (inquire password adapter and the metadata resolver using today's `reconcile_metadata` logic). Keep the crate-root names exposed. Verify `rcloud::RcloneRunner` and `rcloud::HookDependencies` still resolve and the gate holds
- [ ] 6.2 Move push, pull, manifest, marker, hashing, options, fs operations and remote naming from `cli/commands/sync/utils` to `engine`, updating the `use` lines of the tests that import them. Verify the full existing suite passes and the gate holds
- [ ] 6.3 Move the remaining interactive pickers (`path`, `remote`, `hook`, `tag`, `select`) to `prompts`. Verify `grep -rln "inquire" src` lists only `prompts`, `cli` and `tui`
- [ ] 6.4 Replace the ad hoc rclone double in `tests/scenarios/pipeline_test.rs` with a "forbidden" mode of `MockRcloneRunner`. Verify the pipeline tests still pass and only test doubles changed
- [ ] 6.5 Rewrite the layout section of `docs/ARCHITECTURE.md` (layers, dependency rule, where a new feature goes). Verify every path in it exists

## 7. Data-returning status and diff, and the boundary test

- [ ] 7.1 Make `status` and `diff` compute `PathStatus` / `Vec<Change>` in `engine` and format them in `cli`. Verify the existing status and diff unit tests pass with unchanged assertions and the printed output is identical on a sample path
- [ ] 7.2 Add the architecture test: `src/engine` and `src/ports` must not import `clap`, `inquire`, `console`, `crossterm`, `ratatui`, `crate::cli`, `crate::prompts` or `crate::tui`. Verify it passes, and fails when a forbidden `use` is added temporarily

## 8. Whole-change verification

- [ ] 8.1 Run the scenario runner with the baseline binary and with the final binary and diff the listings and markers. Verify the only difference is the `Files` + `Encryption` deletion fix, and the scratch folder is purged
- [ ] 8.2 Verify the test-invariance gate passes for every existing test file, and that `cargo test` and `cargo clippy --all-targets` are green
