# Proposal

## Why

The Zip hook has two remote layouts and each fails somewhere. `Archive` is one
object but re-uploads the whole payload on any change. `Files` uploads only
what changed but leaves one Drive object per file. Measured on a real world
(`Survival_I`, 691 files, 1004 MiB local, ~673 MiB compressed):

- `Files` uploaded ~91 MiB after a play session instead of ~673 MiB.
- Its first push is slow because Drive handles a few files per second: 300
  small files took 57 s the first time and 6 s when one changed, so 691 files
  take about twice that.
- `Archive` and `Files` end at the same size on Drive (673.3 and 673.2 MiB), so
  neither wins on space.

A **pool** groups the files into a fixed number of archives and uploads only
the archives whose content changed. A changed 3 MiB region file re-uploads its
pool (about 42 MiB with 16 pools) instead of the whole world, using about 16
objects instead of 691. The trade is granularity for far fewer objects; the
choice of N is the user's. The idea comes from the original request, "a pool of
files that gets recalculated and only the changed pool is uploaded", and from
the former `TODO.md` entry, now removed.

**Prerequisite:** this change builds on `decouple-sync-engine` and must be
applied after it. It relies on the payload shape (a tree of objects whose
names the hook decides), `engine::state` (reading and writing the rcloud state
on the remote), and an engine that runs against test doubles. Without them,
Pool would repeat the walk through `push`, `pull`, `status` and `path metadata`
that motivated that change.

## What Changes

- New Zip layout `Pool` next to `Archive` and `Files`, with a pool count chosen
  when the hook is configured.
- Files are assigned to pools by a stable rule that depends only on the file's
  relative path and the pool count, so a change to one file touches one pool.
- Each pool is one deterministic archive; the remote directory holds the pool
  archives and the existing state marker, which now also records one content
  digest per pool.
- Push builds and uploads only the pools whose digest changed, and uploads the
  marker only after the pools have uploaded, so a failed push can never leave
  the remote claiming pools it does not hold.
- Pull downloads every pool and restores the tree.
- Mirror deletion removes pool archives that no longer have members; changing
  the pool count re-partitions and cleans up.
- Works with `Encryption`: because change detection uses the plaintext digests
  before building, unchanged pools are neither re-encrypted nor re-uploaded.
- Docs.

**Non-goals**

- No incremental pull. Like `Files`, pull downloads every object.
- No size-based or directory-based assignment, and no automatic rebalancing
  when files grow. A fixed count keeps assignment stable; changing it is an
  explicit, one-time full re-upload.
- No cross-file compression inside a pool (entries are compressed one by one).
- No change to `Archive` or `Files` behavior or to anything already on a remote.
- Not extending plaintext change detection to `Files` + `Encryption`; noted as
  a follow-up in design.md.

## Capabilities

### New Capabilities

- `zip-pool-layout`: the observable behavior of the Pool layout (configuration,
  remote layout, incremental push, pull, mirroring, encryption, error cases).

### Modified Capabilities

None. There are no main specs yet; `decouple-sync-engine` declares no spec
changes.

## Impact

- **Code:** `src/hooks/zip/` (new `pool.rs`, layout enum, config prompt, shape
  effect), the engine's push and pull (pool planning and two-phase upload; they
  consume the shape from `decouple-sync-engine`), `HookContext` (carries the
  per-file hashes the engine already computed), `docs/`.
- **Registry:** `layout: "Pool"` and a new optional `pools` field, which has a
  serde default, so existing registries load. A registry containing `Pool` does
  not load in older binaries (as with `Files`).
- **Dependencies:** none. Pool archives use the existing `zip` crate, so no
  new crate.
