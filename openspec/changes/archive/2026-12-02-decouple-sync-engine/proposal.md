# Proposal

## Why

Building on rcloud is hard where it should be easy. Adding the Zip `Files`
layout touched ~15 files across every layer, because the sync engine decides
by looking at concrete hook kinds. An audit of the codebase (8,981 lines in
`src/`) found the structural causes:

- **Hook knowledge leaks into the engine.** `files_layout(hooks)` and
  `HookConfig::Zip` / `ZipLayout` matches appear in `push.rs` (x3), `pull.rs`
  (x2), `compute_remote_filename.rs`, `marker.rs`, and the `status` and
  `path metadata` handlers read the same decision through `marker.rs`. The
  `Hook` trait only transforms a path, so naming, where rcloud state lives,
  and whether the remote mirrors deletions are all decided by the engine, not
  by the hook that causes them.
- **The engine lives in the CLI layer.** `push`, `pull`, `manifest`, `marker`,
  hashing and remote-name resolution sit in `src/cli/commands/sync/utils/`,
  next to clap and inquire. `extra_metadata.rs` and `select.rs` prompt from
  inside it; `path edit` and `path metadata` import from `sync::utils`.
- **No injection at the engine boundary.** `HookDependencies::production` is
  built at 7 call sites, including inside `push()` and `pull()`, so neither can
  run against the existing `MockRcloneRunner`. Their behavior is only covered
  by manual runs against a real remote.
- **The same mapping is computed twice.** `push` builds `remote_dest` by hand
  while `pull`, `status` and `path metadata` use `remote_location`.
- **A latent bug that the leak hides.** Mirror deletion in `push` assumes the
  per-file suffix is `.zst`, but with `Files` followed by `Encryption` the
  remote objects are `<name>.zst.enc`. By reading the code, deletions then
  target names that do not exist and removed files are never deleted from the
  remote. This has not been reproduced yet; the task list starts by pinning it
  with a test.

Doing this before the Pool layout (`add-pool-layout`) matters: Pool is a third
payload shape, and adding it on top of today's structure would repeat the
15-file walk once more.

## What Changes

- Introduce a **payload shape**: a small value that the push hook pipeline
  produces and the engine consumes. It says what the output is on the remote
  (a single object or a tree of per-file objects), the remote name and object
  suffix, and where rcloud keeps its state (object metadata or a marker file).
  Each hook declares its own effect on the shape; `compute_remote_filename`,
  `resolve_remote_filename` and `files_layout` become thin functions over it
  (same signatures, existing tests call them). The `modifies_name` flag stays,
  since a test asserts `modifies_filename()`; it is no longer consulted by the
  engine for layout decisions.
- Split the codebase into layers with one-way dependencies:
  - `ports`: the traits the engine needs from the outside
    (`RcloneRunner`, `PasswordProvider`, a new `MetadataResolver`).
  - `engine`: push, pull, status/diff computation, manifest, marker, payload
    shape and remote location. It does not depend on clap, inquire, console or
    anything in `cli`/`prompts`.
  - `rclone`: the production `RcloneRunner` (spawns `rclone`).
  - `prompts`: every inquire-based interaction (password, metadata
    reconciliation, path, remote, hook and tag pickers).
  - `cli`: clap parsing, command wiring and output formatting.
- Inject the runner, password provider and metadata resolver into the engine
  from one composition root, instead of `production()` at 7 call sites.
- One remote-location resolver shared by push, pull, status and metadata.
- Guard the boundary with an architecture test that fails when `engine`
  imports a UI crate or a UI module.
- Fix the `Files` + `Encryption` mirror-deletion suffix as a consequence of
  deriving the suffix from the shape.

**Non-goals**

- **The behavior of existing integration tests does not change.** They are the
  oracle for a behavior-preserving change. Only their import paths, and the
  module-path prefix of a moved item, may be edited; assertions, setup and
  logic are untouched. Test doubles (`tests/support`, the ad hoc rclone double
  in `pipeline_test.rs`) may change, and new tests may be added. If a test seems
  to need any other edit, the change stops and the difference is discussed; it
  is never silently adjusted.
- No change to the CLI surface, the registry format, the config files, or any
  name or content on the remote. A path pushed before this change pulls
  after it, and the other way round.
- No new hook kinds and no Pool layout (see `add-pool-layout`).
- No clean-architecture ceremony (entities, use-case classes, DTOs, mappers);
  one adapter and one frontend do not pay for it.
- No change to `Files` payloads without hooks: plain directories keep their
  per-object metadata. Giving them a marker changes the remote layout and
  deserves its own change.
- No TUI work. This change only makes it possible (see design.md).

## Capabilities

### New Capabilities

None. This is a behavior-preserving restructuring and an internal contract, so
the change sets `skip_specs: true`. The behavior the refactor must preserve is
pinned by tests and a remote-layout comparison (design.md, Migration Plan), not
by new requirements.

### Modified Capabilities

None.

## Impact

- **Code:** `src/cli/commands/sync/utils/*` (moves to `src/engine`),
  `src/hooks/dependencies/` (traits to `src/ports`, production runner to
  `src/rclone`, password prompt to `src/prompts`), `src/hooks/macros.rs` and
  `src/config/hook_config.rs` (`HookConfig` gains the shape dispatch), `src/cli/commands/{sync,path,remote}/handlers/*`,
  `src/cli/run.rs` (composition root).
- **Library paths:** items move to `rcloud::engine`, `rcloud::ports`,
  `rcloud::rclone` and `rcloud::prompts`. The integration tests that imported
  them from `rcloud::cli::commands::sync::utils::*` get their `use` lines
  updated. No compatibility re-exports are kept; the crate is not published as
  a library, only the binary and the tests use these paths.
- **Tests:** engine-level tests for `push` and `pull` become possible with the
  existing `MockRcloneRunner`; the ad hoc `PanicRclone` double is replaced by a
  shared one.
- **Docs:** `docs/ARCHITECTURE.md` and `docs/HOOKS.md`.
- **Follow-up:** `add-pool-layout` depends on this change.
