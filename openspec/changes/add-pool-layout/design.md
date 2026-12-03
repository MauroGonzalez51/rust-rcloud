# Design

## Context

See proposal.md for motivation and the spec for the observable behavior. What
shapes the approach (`decouple-sync-engine` is applied):

- The engine scans the source once and has a SHA-256 per file (`Scan.files`),
  used for the global hash and the manifest. Pool reuses those hashes; it does
  not read the files again to decide what changed.
- The payload shape (`PayloadShape`) is a tree whose object names the hook
  decides. The rcloud state on the remote lives in the marker (`.rcloud.json`),
  a string-to-string map; keys starting with `rcloud-` are reserved, so shard
  entries cannot collide with user metadata.
- `Hook` has an impure `acquire` and a pure `transform`; the engine runs
  against injected ports, so a hook can read the remote through the runner and
  tests can drive it with `MockRcloneRunner`.
- Today `push` calls `state::attach`, which writes the marker into the output
  directory, then makes one `transfer` of that directory, then deletes remote
  files that the previous local manifest knew and the upload no longer holds.
- `engine::force` skips a push whose global hash matches the stored one,
  unless `--force`.
- `Archive` builds the whole zip in a `Vec<u8>`; Pool must not copy that.
- The `zip` crate (already a dependency, with the zstd method) writes entries
  with explicit timestamps and permissions.
- Nothing in the registry stops two paths from sharing a remote directory or
  nesting one inside another.

## Goals / Non-Goals

**Goals:**
- A changed file costs one shard upload; an unchanged shard is neither read,
  compressed, encrypted nor uploaded.
- A failed or interrupted push can never leave the remote claiming content it
  does not hold.
- The engine stays generic: it learns nothing about pools.
- `Auto` decides locally and never re-partitions unless it pays back.

**Non-Goals:**
- Anything listed as a non-goal in proposal.md.
- A new dependency.

## Decisions

### 1. Assignment: hash of the path modulo N

`shard(path) = u64::from_be_bytes(sha256(path)[..8]) % N`, with the path taken
relative to the source and `/`-separated, so every platform agrees. It depends
on nothing but the path and N, which is what the spec requires.

**Alternatives:** by directory (uneven, and a world has a few big
directories); first-fit by size (unstable: one new file shifts others between
shards, dirtying several); rendezvous hashing (moves only ~1/N of the files when
N changes, but costs N hashes per file, and N changes rarely and explicitly).

### 2. A shard is one deterministic zip

`shard-<idx>.zip`, the index padded to `max(3, digits(N - 1))`. Entries are
sorted by relative path, compressed with zstd at the hook's level, with the
epoch as modification time and fixed permissions `0644`, and are streamed to a
temporary file one source file at a time. Measured: building a shard from
200 MiB of incompressible files raised the process peak from 7 to 13 MiB. Same inputs, same bytes (spec:
Deterministic shard archives), so even with the marker lost, `rclone
--checksum` recognises identical shards. With Encryption the random nonce
breaks byte equality, which is why the spec scopes that scenario to the
unencrypted case.

**Alternatives:** `tar` + zstd (cross-file compression, but a new crate, and
region files are already compressed so it gains almost nothing); a zip per file
is `Files`. File modes and mtimes are not preserved, like `Files` today.

### 3. The shard count: a `Shards` setting

```rust
pub enum Shards {
    Auto,
    Count(u32),
}
```

`ZipHook` gets `shards: Shards`, with a serde default of `Auto`, used by the
Pool layout and ignored by the others. The registry reads and writes it as `16`
or `"auto"` (a small hand-written serde, since the derived form would be
`{"Count":16}`). Only the push config uses it; pull reads the count from the
marker. `Count` is validated 1..=1024 when configured and again at push time,
since the registry can be edited by hand.

The prompt offers `Auto` or a fixed count, and shows a **recommended** count
next to it: `ceil(source size / 32 MiB)` rounded up to a power of two, clamped
to 4..=64 (the same value `Auto` uses on a first push). The user can accept the
recommended count, type another, or choose `Auto`.

### 4. `Auto`: decided locally, changed only when it pays back

`Auto` runs in `acquire`, on the CPU, with data the push already has: file
paths and sizes from the scan, and the previous local manifest.

- **No history** (first push, no local manifest, or no marker on the remote):
  use the recommended count of Decision 3.
- **With history**: the current count `N` is read from `rcloud-shards` in the
  marker. The files that differ from the previous manifest are a sample of what
  a push changes. For each candidate `M` in {4, 8, 16, 32, 64}, estimate the
  bytes a push of that sample would upload: the sum of the sizes of every shard
  that holds a changed file (raw size, as a proxy for compressed size). Switch
  to the candidate with the largest `saving = bytes(N) - bytes(M)` only when
  `saving * K > total size`, with `K = 5` a fixed constant: re-uploading
  everything must repay itself within five typical pushes. An empty sample
  keeps `N`.
- A switch is logged with the old and new count and the estimated saving. A
  fixed count (`Count`) never goes through this.

One push can never justify a switch on its own, because keeping `N` uploads
only the dirty shards while a switch uploads everything. That is why the rule
looks at the repayment over several pushes. One sample is noisy; `K` is what
absorbs a push that happened to touch many files.

**Alternatives:** size-only with a 2x band (ignores what actually changes);
recompute and apply every push (oscillates near a threshold and re-uploads
everything each time it crosses).

### 5. The marker declares the layout and records the shard state

Keys written into `.rcloud.json` for a Pool path, besides the existing
`rcloud-hash` and `rcloud-user-*`:

- `rcloud-payload = zip-pool`.
- `rcloud-shards = N`.
- `rcloud-shard-<idx> = digest` for every non-empty shard.

`Files` writes `rcloud-payload = zip-files`. A marker without `rcloud-payload`
declares nothing and is not compared, so every remote pushed before this change
keeps working with no migration, and its next push adds the key. The one
protection lost is a `Pool` push over a key-less `Files` directory, which is
not detected until that key exists.

The value comes from the payload shape: the tree variant carries an id (`zip-files`
or `zip-pool`) set by the hook's shape effect, and the engine only compares two
strings. It does not know what a pool is. The value names the layout, not the
hook chain, so adding Encryption to an already-pushed path is not detected (a
non-goal).

**Alternatives:** two keys, `rcloud-hook` and `rcloud-layout` (the engine would
need "hook" and "layout" as generic concepts for little gain); a suffix chain in
the value such as `zip-pool:.zip.enc` (would also catch Encryption changes, but
the user chose explicit layout values only).

### 6. Layout mismatch: pull fails, push needs `--force`

Both directions read the marker before moving data, through `engine::state`.

- **Pull**: if `rcloud-payload` differs from the configured layout, fail before
  downloading, naming both values.
- **Push**: if it differs, fail with the same message and say to purge the
  remote directory or pass `--force`. With `--force` the push goes on and
  leaves the old layout's objects in place (spec: Foreign objects are kept).
  `path edit` already warns that the old remote copy stays.
- **No marker at all** (never pushed, or `Files` from before markers): nothing
  to compare. Pull falls back to the old guard: if the directory holds entries
  but no shard archive, fail without touching local data, mirroring `Files`.

### 7. One path per remote directory

The registry rejects, when a path is added or its remote path is edited, a remote
location that equals another path's on the same remote, contains it, or is
contained in it. Editing anything else about a path never trips it, so a registry
that already shares a directory can still be maintained.
The check is one function over the registry, run by `path add` and `path edit`.
A registry that already breaks the rule still loads, and `push` warns once per
run naming the other path. Pull and status are untouched.

This holds for every layout, not only Pool, because the marker and the object
names collide the same way for `Files`.

**Alternative:** a marker holding an array with one entry per path (rejected).
It saves the marker from being overwritten but not the data objects
(`shard-000.zip`, or the same `<file>.zst`), nor mirror deletion, which would
need to know whose object each one is. Each entry would need a key stable
across machines (the registry `id` is local), and two machines pushing at once
would lose each other's entry on read-modify-write. The marker format would
also change for good. A directory already has a single owner by construction:
`remote_path` defines it.

### 8. Change detection by digest, recorded in the marker

`digest(shard) = sha256` over the format version, N, and the sorted
`(path, file hash)` lines of its included files (exclusions applied first). A
shard is **changed** when its digest differs from the marker's, when
`rcloud-shards` differs from the current N (repartition: all shards), or when
`--force` is given. The zstd level is not in the digest: changing it alone does
not rebuild (documented). Because this works on plaintext hashes before
anything is built, encryption's random nonce does not matter: unchanged shards
are never built, so never re-encrypted.

### 9. The hook plans and builds; the engine stays generic

The engine reads the remote marker and hands it to the hooks on the context,
with the remote location, the final payload shape and the `--force` flag (a
`PushTarget`). The Pool hook then, in `transform`, lists the remote directory
through the injected runner (like Backup, whose `transform` is also impure by
design; `acquire` stays empty so a pipeline that calls `transform` directly
keeps working), resolves the count (Decision 4), plans (pure) and builds only
the changed shards into the output directory. It reports a **payload outcome**
on the context:

```rust
pub struct PayloadOutcome {
    /// Extra entries for the marker (the shard digests, N and the payload id).
    pub state: BTreeMap<String, String>,
    /// Remote objects, relative to the payload directory, to delete once the
    /// upload has succeeded (shards that no longer have members).
    pub remove: Vec<String>,
}
```

`remove` is derived from the previous marker: the `rcloud-shard-*` keys that
the new plan does not use. Only objects rcloud recorded are touched, so a
marker lost means leftovers stay (they look foreign).

The `PushTarget` carries the final payload shape so the hook names objects as
they will appear remotely (`shard-007.zip`, or `shard-007.zip.enc` when
Encryption follows), both when checking the listing and when naming what to
remove. `HookContext` also gains the per-file hashes the engine already has,
and those of the last sync (push only).

**Alternative:** plan in the engine. Rejected: it needs the exclude patterns
and the shard format, which is exactly the hook knowledge `decouple-sync-engine`
removes from the engine.

### 10. Two-phase upload, marker last

When a hook reported an outcome, push changes in three places:

1. `state::attach` does not write the marker into the output directory.
2. Phase 1 uploads the output directory (shards only). Then the `remove` list
   is deleted. Phase 2 uploads the marker alone, from a temporary directory
   that holds only it, merged with `state`. The `RcloneRunner` port does not
   change.
3. The manifest-based mirror deletion is skipped. It compares the previous
   source files with the uploaded names, which means nothing for shards and,
   with only the changed shards in the output directory, would act on the wrong
   set. `remove` replaces it.

If phase 1 fails, the marker still holds the previous digests and the next push
redoes the missing shard. If the marker upload fails after the deletions, the
next push recomputes the same `remove` from the old marker and deletes again;
`delete_file` only logs a failure, so it is safe to repeat. This differs from
`Files`, which can ship the marker with the files because rclone's checksum
re-checks the real files; for Pool the digests are what lets a push skip
building, so a marker ahead of the data would be silent corruption.

### 11. Do not trust the marker alone

Before treating a shard as unchanged, the hook checks that its object is in the
remote listing (one `lsf` of at most N entries). A shard missing from the remote
(manually deleted) is rebuilt even if its digest matches. This check only runs
when the push goes ahead: `engine::force` still skips a push whose global hash
matches, so a shard deleted by hand is noticed on the next push that changes
something, or with `--force` (spec: A shard is missing on the remote).

### 12. Pull

Check the layout (Decision 6), download the directory, drop the marker (the
engine already does this for tree payloads), unzip every `shard-*.zip` into the
tree. If entries exist but none is a shard archive and there was no marker to
tell, fail without touching local data. Pull is not incremental (non-goal).

### 13. Layout enum and the shape

The layout enum gets a unit variant `Pool`, as in `layout: archive | files |
pool`. The Pool effect on the payload shape is a tree of shard archives, name
without `.zip`, with the id `zip-pool`; Encryption keeps appending its suffix.

### 14. Switching layouts or N

`path edit` already clears the stored hash and remote filename and warns that
the old remote copy stays. Changing N is handled by Decision 8 (all shards
rebuilt) and removes the old partition's archives through `remove`. Switching
from `Files` to `Pool` on the same remote directory is a layout mismatch
(Decision 6): it needs `--force`, and the old `.zst` objects stay because the
push only deletes what it recorded.

## Risks / Trade-offs

- **A wrong digest leaves a stale shard unnoticed** → two-phase upload, the
  listing check, a format version inside the digest, and `--force` as an
  escape hatch that rebuilds everything.
- **A noisy change sample makes `Auto` switch** → `K = 5` and the rule that a
  switch must repay itself; every switch is logged with its reason.
- **`Auto` has no history on a new machine** → it keeps the count from the
  marker, or the recommended count if there is none.
- **The marker is plaintext** and now shows N, the layout and per-shard digests
  (hashes of file hashes, same class of exposure as `rcloud-hash`); Encryption
  does not hide it → documented.
- **Uneven shards** with a small N or a few huge files → the push logs the size
  of each shard it builds so N can be tuned.
- **Zip determinism can drift with a `zip` crate upgrade** → at worst a
  one-time re-upload; the format version in the digest makes a deliberate
  change explicit.
- **A hook now does remote I/O** → one `lsf`, in `transform` through the
  injected runner (as Backup does), covered by the mock runner.
- **File modes and mtimes are lost** → same as `Files`; documented.
- **A stricter push on layout mismatch** → only when the marker declares a
  different layout (a marker with no key declares nothing and never blocks); `--force`
  overrides.
- **Old registries with shared directories keep loading** → the push warns; the
  rule is enforced only when a path is added or edited.

## Migration Plan

Additive: no registry or remote migration, and `Archive` is untouched. The
`Files` marker gains one key; a marker without it is not compared. Land in
order: the marker key and the layout check, the one-path-per-directory check,
context plumbing and the outcome in the engine (with tests on the mock), then
layout/config/shape, then assignment, plan and build, then `Auto`, then push,
then pull, then docs. Each step is green on `cargo test` and `cargo clippy
--all-targets`. Final verification runs the spec's scenarios against a scratch
folder on the real remote with an isolated config, and purges it afterwards.
Rollback is reverting the commits; a registry that already contains `layout:
"Pool"` will not load in an older binary (as with `Files`), so edit it back
first.

## Open Questions

- Resolved: the manifest holds hashes only, so `Auto` takes file sizes from a
  `stat` of each included file during the push.
- Whether switching to `Pool` should offer to purge leftovers of the previous
  layout. Does not change the spec.
- Extending plaintext change detection to `Files` + `Encryption`, which would
  stop re-encrypting unchanged files. Separate change.
