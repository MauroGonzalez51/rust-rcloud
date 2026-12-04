# Hooks

Using the built-in hooks. To write your own, see [HOOKS.md](HOOKS.md).

Hooks transform content around a transfer. On push they run in order before
upload; on pull they run in reverse order after download.

| Hook           | On push                     | On pull      |
| -------------- | --------------------------- | ------------ |
| **Zip**        | Zstd-compress into archive  | Extract      |
| **Encryption** | AES-256-GCM encrypt         | Decrypt      |
| **Backup**     | Rotated local/remote copies | Rotated copy |

Hooks are attached to a path when you run `rcloud path add`. To add your own
hook type, see [`docs/HOOKS.md`](docs/HOOKS.md).

Zip has three remote layouts, picked once when you add the hook:

| Layout      | On the remote                       | A one-file change uploads | Remote objects |
| ----------- | ----------------------------------- | ------------------------- | -------------- |
| **Archive** | one `.zip` (the default)            | everything                | 1              |
| **Files**   | one `.zst` per file                 | that file                 | one per file   |
| **Pool**    | a few `.zip` archives (shards)      | the shard holding it      | the shard count |

**Archive** needs nothing more. **Files** and **Pool** need a directory, keep
their state in a small `.rcloud.json` inside the remote directory (rewritten on
every push, so `sync status`, `path metadata` and pull read an up-to-date
state) and remove from the remote what you delete locally.

**Files** is the finest grain, but Drive handles only a few small files per
second, so the first push of a big directory is slow. **Pool** groups the files
into a fixed number of archives, named `shard-000.zip`, `shard-001.zip`, ...,
and uploads only the shards whose content changed. A file always lands in the
same shard (it depends only on its path and the shard count), so a change
touches one shard. The trade is granularity for far fewer objects: a world of
691 files is about 16 objects instead of 691.

`rcloud path add` (and `rcloud path edit`) asks how many shards a Pool uses:

- a **count** from 1 to 1024, with a recommended one for the size of your
  source (about 32 MiB per shard, a power of two between 4 and 64);
- **Auto**: rcloud works the count out on every push, locally. The first push
  uses the recommended count. After that it keeps the count the remote records
  unless another count would upload so much less on typical pushes (judged from
  the files that changed since the last sync) that the full re-upload of
  changing it pays for itself within five pushes. It logs every change and why.

Changing the count re-uploads every shard once and removes the old ones.
Combined with Encryption, a Pool re-encrypts and uploads only the shards that
changed; Files re-encrypts every file with a fresh nonce, so everything uploads
again.

Measured on a copy of a real world (696 files, 1007 MiB, 674 MiB compressed at
level 9) against Google Drive, after a simulated play session that changes 30
region files:

| Layout                | First push | Remote objects | Uploaded after the session | Second push |
| --------------------- | ---------- | -------------- | -------------------------- | ----------- |
| Archive               | 321 s      | 1              | 674 MiB (the whole file)   | -           |
| Files                 | 336 s      | 697            | 22.5 MiB                   | 328 s       |
| Pool, 16 shards       | 351 s      | 17             | 674 MiB (every shard)      | 189 s       |

`Pool` with `Auto` was not measured here. A Pool uploads whole shards, so the shard count decides how much a session
costs: when a session touches many files they land in most shards. With 16
shards, 30 changed files dirtied every shard, and a Pool then uploaded as much
as an Archive. Pool wins when the changes are few and local, or when the count
is high enough that few shards are dirty; Files remains the least data per
push, at the price of one Drive object per file.

The remote directory records which layout wrote it (`rcloud-payload` in the
marker). Pulling it with another layout fails before anything is downloaded, and
a push over another layout needs `rcloud sync path <ID> --direction push -F`.
A remote directory belongs to one path: `rcloud path add` and `rcloud path edit`
reject a remote path that is the same as, or inside, another path's.

Encrypted files use a `MARKER | SALT | NONCE | CIPHERTEXT` layout with a random
per-file salt, so the same password derives a distinct key per file.
