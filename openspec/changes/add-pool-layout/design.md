# Design

## Context

See proposal.md for motivation and the spec for the observable behavior. What
shapes the approach (assuming `decouple-sync-engine` is applied):

- The engine scans the source once and has a SHA-256 per file (`Files`), used
  for the global hash and the manifest. Pool reuses those hashes; it does not
  read the files again to decide what changed.
- The payload shape is a tree whose object names the hook decides. The rcloud
  state on the remote lives in the marker (`.rcloud.json`), a string-to-string
  map; keys starting with `rcloud-` are reserved, so pool entries cannot
  collide with user metadata.
- `Hook` has an impure `acquire` and a pure `transform`; the engine runs
  against injected ports, so a hook can read the remote through the runner and
  tests can drive it with `MockRcloneRunner`.
- Today's `Files` layout uploads the output directory with one `rclone copy`,
  marker included, and mirrors deletions from the previous manifest.
- `Archive` builds the whole zip in a `Vec<u8>`; Pool must not copy that.
- The `zip` crate (already a dependency, with the zstd method) writes entries
  with explicit timestamps and permissions.

## Goals / Non-Goals

**Goals:**
- A changed file costs one pool upload; an unchanged pool is neither read,
  compressed, encrypted nor uploaded.
- A failed or interrupted push can never leave the remote claiming content it
  does not hold.
- The engine stays generic: it learns nothing about pools.

**Non-Goals:**
- Anything listed as a non-goal in proposal.md.
- A new dependency.

## Decisions

### 1. Assignment: hash of the path modulo N

`pool(path) = u64::from_be_bytes(sha256(path)[..8]) % N`, with the path taken
relative to the source and `/`-separated, so every platform agrees. It depends
on nothing but the path and N, which is what the spec requires.

**Alternatives:** by directory (uneven, and a world has a few big
directories); first-fit by size (unstable: one new file shifts others between
pools, dirtying several); rendezvous hashing (moves only ~1/N of the files when
N changes, but costs N hashes per file). N changes rarely and explicitly, so the
simple modulo wins; revisit if users retune N often.

### 2. A pool is one deterministic zip

`pool-<idx>.zip`, the index padded to `max(3, digits(N - 1))`. Entries are
sorted by relative path, compressed with zstd at the hook's level, with the
epoch as modification time and fixed permissions `0644`, and are streamed to a
temporary file one source file at a time. Same inputs, same bytes (spec:
Deterministic pool archives), so even with the marker lost, `rclone --checksum`
recognises identical pools.

**Alternatives:** `tar` + zstd (cross-file compression, but a new crate, and
region files are already compressed so it gains almost nothing); a zip per file
is `Files`. File modes and mtimes are not preserved, like `Files` today.

### 3. Change detection by digest, recorded in the marker

`digest(pool) = sha256` over the format version, N, and the sorted
`(path, file hash)` lines of its included files (exclusions applied first).
The marker gets one entry per non-empty pool, `rcloud-pool-<idx> = digest`, and
`rcloud-pools = N`. A pool is **changed** when its digest differs from the
marker's, when `rcloud-pools` differs from the current N (repartition: all
pools), or when `--force` is given. Because this works on plaintext hashes
before anything is built, encryption's random nonce does not matter: unchanged
pools are never built, so never re-encrypted (spec: Encryption composes).

### 4. The hook plans and builds; the engine stays generic

In `acquire` the Pool hook reads the marker and lists the remote directory. In
`transform` it plans (pure) and builds only the changed pools into the output
directory. It reports a **payload outcome** on the context:

```rust
pub struct PayloadOutcome {
    /// Extra entries for the marker (the pool digests and N).
    pub state: BTreeMap<String, String>,
    /// Remote objects, relative to the payload directory, to delete once the
    /// upload has succeeded (pools that no longer have members).
    pub remove: Vec<String>,
}
```

The engine knows nothing about pools: it uploads what the pipeline produced,
deletes `remove`, and merges `state` into the marker. The context carries the
final payload shape so the hook names objects as they will appear remotely
(`pool-007.zip`, or `pool-007.zip.enc` when Encryption follows), both when
checking the listing and when naming what to remove. `HookContext` also gains
the per-file hashes the engine already has (push only).

**Alternative:** plan in the engine. Rejected: it needs the exclude patterns
and the pool format, which is exactly the hook knowledge `decouple-sync-engine`
removes from the engine.

### 5. Two-phase upload, marker last

Phase 1 uploads the output directory without the marker. Then the `remove`
list is applied. Phase 2 uploads the marker. If phase 1 fails, the marker still
holds the previous digests and the next push redoes the missing pool. This
differs from `Files`, which can ship the marker with the files because rclone's
checksum re-checks the real files; for Pool the digests are what lets a push
skip building, so a marker ahead of the data would be silent corruption.

### 6. Do not trust the marker alone

Before treating a pool as unchanged, the hook checks that its object is in the
remote listing (one `lsf` of at most N entries). A pool missing from the remote
(manually deleted) is rebuilt even if its digest matches (spec: A pool is
missing on the remote).

### 7. Pull

Download the directory, drop the marker (the engine already does this for tree
payloads), unzip every `pool-*.zip` into the tree. If entries exist but none is
a pool archive, fail without touching local data, mirroring the `Files` guard.
Pull is not incremental (non-goal).

### 8. Configuration

`ZipHook` gets `pools: Option<u32>` (serde default; only the push config
carries it, since pull needs no count). The layout enum gets a unit variant
`Pool`, as in `layout: archive | files | pool`. The count is validated 1..=1024
when configured and again at push time, since the registry can be edited by
hand. The prompt's help suggests N around the source size divided by 40 MiB.

### 9. Switching layouts or N

`path edit` already clears the stored hash and remote filename and warns that
the old remote copy stays. Changing N is handled by Decision 3 (all pools
rebuilt) and removes the old partition's archives through `remove`. Switching
from `Files` to `Pool` on the same remote directory leaves the old `.zst`
objects: the push only deletes what it recorded (spec: Foreign objects are
kept).

## Risks / Trade-offs

- **A wrong digest leaves a stale pool unnoticed** → two-phase upload, the
  listing check, a format version inside the digest, and `--force` as an
  escape hatch that rebuilds everything.
- **The marker is plaintext** and now shows N and per-pool digests (hashes of
  file hashes, same class of exposure as `rcloud-hash`); Encryption does not
  hide it → documented.
- **Uneven pools** with a small N or a few huge files → the push logs the size
  of each pool it builds so N can be tuned; no automatic rebalancing.
- **Zip determinism can drift with a `zip` crate upgrade** → at worst a
  one-time re-upload; the format version in the digest makes a deliberate
  change explicit.
- **A hook now does remote I/O** → only in `acquire`, which the trait defines
  for that purpose, and covered by the mock runner.
- **File modes and mtimes are lost** → same as `Files`; documented.

## Migration Plan

Purely additive: no registry or remote migration, and `Archive` and `Files`
paths are untouched. Land in order: context plumbing and the outcome in the
engine (with tests on the mock), then layout/config/shape, then assignment,
plan and build, then push, then pull, then docs. Each step is green on
`cargo test` and `cargo clippy --all-targets`. Final verification runs the
spec's scenarios against a scratch folder on the real remote with an isolated
config, and purges it afterwards. Rollback is reverting the commits; a registry
that already contains `layout: "Pool"` will not load in an older binary (as
with `Files`), so edit it back first.

## Open Questions

- Whether the configuration prompt should read the source size and propose N
  itself (the 16 default stays). Does not change the spec.
- Whether switching to `Pool` should offer to purge leftovers of the previous
  layout. Does not change the spec.
- Extending plaintext change detection to `Files` + `Encryption`, which would
  stop re-encrypting unchanged files. Separate change.
