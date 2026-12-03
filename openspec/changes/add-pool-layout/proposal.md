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

A **pool** groups the files into a fixed number of archives, called **shards**,
and uploads only the shards whose content changed. A changed 3 MiB region file
re-uploads its shard (about 42 MiB with 16 shards) instead of the whole world,
using about 16 objects instead of 691. The trade is granularity for far fewer
objects. The number of shards is the user's choice, or rcloud's: with `Auto` it
is computed locally, from the files and from what each push changes, to upload
as little as possible over time.

The idea comes from the original request, "a pool of files that gets
recalculated and only the changed pool is uploaded", and from the former
`TODO.md` entry, now removed.

Two gaps in what exists today make the layout unsafe unless this change closes
them, so they are part of it:

- A remote directory says nothing about what it holds. A pull configured for
  one layout against a directory pushed with another can only guess ("no
  archives found, maybe another layout").
- Nothing stops two paths from sharing a remote directory, or one from sitting
  inside the other. For a payload with a marker that means two paths overwrite
  the same `.rcloud.json` and the same object names.

**Builds on** `decouple-sync-engine` (applied in 0.7.4): the payload shape (a
tree of objects whose names the hook decides), `engine::state` (reading and
writing the rcloud state on the remote), and an engine that runs against test
doubles. Without them, Pool would repeat the walk through `push`, `pull`,
`status` and `path metadata` that motivated that change.

## What Changes

- New Zip layout `Pool` next to `Archive` and `Files`, with a new setting
  `shards: N | Auto` chosen when the hook is configured. The prompt shows a
  recommended value, computed from the source size, and offers `Auto`.
- Files are assigned to shards by a stable rule that depends only on the file's
  relative path and the shard count, so a change to one file touches one shard.
- Each shard is one deterministic archive. The remote directory holds the shard
  archives and the existing state marker, which now also records the shard
  count and one content digest per shard.
- With `Auto`, each push computes the shard count locally. The first push uses
  a size-based count; later pushes change it only when the data saved by a
  better count repays the full re-upload that changing it costs.
- The marker declares what the directory holds: `rcloud-payload` is `zip-files`
  or `zip-pool`. A marker without it declares nothing and is not compared, so
  existing remotes keep working; the next push adds the key. Pull and push
  compare it with the configured layout before moving any data.
- Push builds and uploads only the shards whose digest changed, and uploads the
  marker only after the shards have uploaded, so a failed push can never leave
  the remote claiming shards it does not hold.
- Pull downloads every shard and restores the tree.
- Mirror deletion removes shard archives that no longer have members. Changing
  the shard count re-partitions and cleans up.
- Works with `Encryption`: because change detection uses the plaintext digests
  before building, unchanged shards are neither re-encrypted nor re-uploaded.
- A remote directory belongs to one path: adding or editing a path is rejected
  when its remote location equals or contains another path's, or is contained
  in it. Registries that already break this still load, and a push warns.
- `Files` starts writing `rcloud-payload = zip-files` in its marker.
- Docs.

**Non-goals**

- No incremental pull. Like `Files`, pull downloads every object.
- No size-based or directory-based assignment, and no per-file rebalancing.
  A fixed count keeps assignment stable; changing it is a one-time full
  re-upload, which `Auto` only does when it pays back.
- No cross-file compression inside a shard (entries are compressed one by one).
- No change to `Archive` behavior or to anything already on a remote.
- Not detecting that `Encryption` was added to or removed from a path already
  pushed; `rcloud-payload` names the layout, not the hook chain.
- Not extending plaintext change detection to `Files` + `Encryption`; noted as
  a follow-up in design.md.
- Not sharing one remote directory between paths (a marker holding one entry
  per path was considered and rejected, see design.md).

## Capabilities

### New Capabilities

- `zip-pool-layout`: the observable behavior of the Pool layout (configuration,
  `Auto`, remote layout, marker, incremental push, pull, mirroring, encryption,
  layout mismatch, one path per remote directory, error cases).

### Modified Capabilities

None. There are no main specs yet.

## Impact

- **Code:** `src/hooks/zip/` (new `pool.rs`, layout enum, `Shards` type, config
  prompt, shape effect), the engine's push and pull (shard planning,
  two-phase upload, layout check; they consume the shape), `HookContext`
  (carries the per-file hashes the engine already computed), the path registry
  (the one-path-per-directory check), `docs/`.
- **Registry:** `layout: "Pool"` and a new `shards` field (`16` or `"auto"`)
  with a serde default, so existing registries load. A registry containing
  `Pool` does not load in older binaries (as with `Files`).
- **Remote:** the `Files` marker gains one key; old marker files still read.
- **Dependencies:** none. Shard archives use the existing `zip` crate.
