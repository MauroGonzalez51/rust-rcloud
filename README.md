# 🚀 rcloud

A powerful CLI wrapper for [rclone](https://rclone.org/) that simplifies cloud storage synchronization with support for hooks, tags, and automated workflows.

[![Release](https://img.shields.io/github/v/release/MauroGonzalez51/rust-rcloud)](https://github.com/MauroGonzalez51/rust-rcloud/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

---

## ✨ Features

- 🔄 **Bidirectional Sync**: Push and pull files/directories to/from cloud storage
- 🪝 **Hook System**: Apply transformations (compression, encryption, etc.) before syncing
- 🏷️ **Tag-Based Organization**: Group paths by tags for batch operations
- 🔒 **Transaction Safety**: Automatic rollback on configuration errors
- 📦 **Compression Support**: Built-in ZIP compression with exclusion patterns
- 🔍 **Hash Verification**: Skip unchanged content automatically
- 🎯 **Interactive CLI**: Intuitive prompts for configuration
- 📊 **Registry Management**: JSON-based configuration with file locking

---

## 📥 Installation

### Windows

#### Using PowerShell (Recommended)

```powershell
irm https://github.com/MauroGonzalez51/rust-rcloud/releases/latest/download/rcloud-installer.ps1 | iex
```

#### Using MSI Installer

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/MauroGonzalez51/rust-rcloud/releases/latest/download/rcloud-installer.sh | sh
```

#### From Source

```bash
git clone https://github.com/MauroGonzalez51/rust-rcloud.git
cd rust-rcloud
cargo install --path .
```

---

## ✅ Prerequisites

rcloud drives the [`rclone`](https://rclone.org/downloads/) binary; it does not
talk to cloud providers directly. Before using rcloud:

1. Install `rclone` and make sure it is on your `PATH` (or point rcloud at it
   with `--rclone` / the `RCLONE_PATH` environment variable).
2. Configure your remotes in rclone itself (`rclone config`). rcloud references
   those remotes by name.

Verify your setup at any time:

```bash
rcloud configure
```

---

## 🚀 Quick Start

```bash
# 1. Register a remote you already configured in rclone (pick it from the list).
rcloud remote add

# 2. Map a local path to a remote path (prompts for hooks and tags).
rcloud path add --remote-id <REMOTE_ID> \
  --local-path ~/Documents/notes \
  --remote-path backups/notes

# 3. Push it.
rcloud sync path <PATH_ID> --direction push

# 4. Pull it back somewhere else.
rcloud sync path <PATH_ID> --direction pull
```

Run `rcloud` with no arguments to open the interactive TUI, which exposes the
same operations as a navigable menu. Move with the arrow keys or the
configured letters (`j`/`k`), open with `Enter`, go back with `Esc` (or `q`), and
quit with `q` at the top or `Ctrl+C` anywhere. A command that fails or is
cancelled returns to the menu.

---

## 📖 Commands

Every command works both non-interactively (with flags) and interactively
(prompting for anything omitted).

### Remotes

```bash
rcloud remote list                        # list configured remotes
rcloud remote add [--name <N>] [--provider <P>]   # picks from `rclone listremotes`
rcloud remote update --id <ID> [--name <N>] [--provider <P>]   # re-detects provider and features
rcloud remote remove --id <ID>
rcloud remote ls <REMOTE_PATH>            # e.g. mydrive:documents
rcloud remote ls --path-config <PATH_ID> # resolve the path from the registry
```

### Paths

```bash
rcloud path list
rcloud path add --remote-id <ID> --local-path <PATH> --remote-path <PATH>
rcloud path edit [--id <ID>]   # change local path, remote path and hooks (prefilled)
rcloud path remove --id <ID>
rcloud path metadata [--id <ID>] [--all]  # show the metadata stored on the remote copy
```

### Sync

```bash
rcloud sync status [--path-id <ID>]... [--tags tag1,tag2]
rcloud sync diff [--path-id <ID>]... [--tags tag1,tag2]
rcloud sync path <PATH_ID> --direction <push|pull> [-F|--force] [-C|--clean] [--metadata KEY=VALUE]...
rcloud sync [--path-id <ID>]... [--tags tag1,tag2] [-F] [-C]
```

- `--force` / `-F`: sync even if the content hash is unchanged. A forced push
  rewrites an identical remote copy, so changed metadata lands on it.
- `--clean` / `-C`: remove the local destination before a pull.
- `--metadata KEY=VALUE` (repeatable): extra metadata to attach on push. Without
  it, an interactive push asks for metadata keys (Enter skips). Keys starting
  with `rcloud-` are reserved.
  If the remote object already has user metadata, push lists it in a
  multi-select (all preselected) and asks each kept value, prefilled. A
  `--metadata` value that differs from the remote one wins as the default, and
  the prompt shows the value it overwrites. Unselected keys are blanked.
- `sync` (no subcommand) syncs several paths: repeat `--path-id`, add `--tags`,
  or give neither to pick them from a multi-select.
- `sync status [--path-id <ID>]... [--tags ..]` compares the local hash, the hash of the last sync and the remote
  hash per path and prints what each needs (push, pull, diverged, ...). It
  transfers nothing. Same selection as `sync`: ids, tags, or a multi-select.
- `sync` asks for the direction of each path, one by one.

#### Output

The commands that print data (`path list`, `remote list`, `remote ls`,
`sync status`, `sync diff`, `path metadata`) share one contract:

- Only data goes to stdout. Logs, warnings, errors and prompts go to stderr, so
  `rcloud ... | other-tool` only receives data.
- `--output <text|json>` (global, default `text`). `json` prints one array of
  objects with fixed field names and nothing else; an empty result is `[]`.
- `text` prints one aligned line per record, always in the same order: the id,
  what the record is about, then its state and details. Ids are shown as their
  first 8 characters (like a short git hash). `json` carries the full id.
- Anything that takes an id (`--path-id`, `--id`, `--remote-id`,
  `sync path <PATH_ID>`, ...) accepts the full id or a unique prefix of at
  least 4 characters, so the id shown in `text` can be pasted back. An ambiguous
  prefix is an error listing the matches.
- No ANSI colors when stdout is not a terminal.

```bash
rcloud sync status --output json
# [{"id": "...", "local_path": "...", "remote_path": "...",
#   "status": "local_changed", "action": "push", "error": null}]
```

JSON fields: `path list` has `id`, `local_path`, `remote_path`, `remote_id`,
`hooks`, `tags`. `remote list` has `id`, `name`, `provider`, `metadata`
(`yes`, `no`, `unknown`). `sync status` has `id`, `local_path`, `remote_path`,
`status` (`unchanged`, `local_changed`, `remote_changed`, `diverged`,
`never_synced`, `local_missing`, `remote_unknown`, `error`), `action` (`push`,
`pull` or `null`) and `error`. `sync diff` has `id`, `local_path`, `baseline`,
`error` and `changes` (`{kind, file}`). `path metadata` has `id`,
`remote_path` and `metadata`. `remote ls` is an array of strings.

#### Remote metadata

On push, rcloud stores the content hash on the remote object (`rcloud-hash`)
as custom metadata. On pull it reads that hash first and skips the download
when it matches the local content. This needs a backend that stores custom
metadata (Google Drive does); rcloud detects that from
`rclone backend features` when you add a remote, and falls back to the plain
flow on backends that do not.

User metadata is stored as `rcloud-user-<KEY>`, so it stays apart from rcloud's
own keys and from what the backend adds (`mtime`, `owner`, ...). Some backends
(Drive) merge metadata on overwrite and cannot delete a key, so a dropped key is
written with an empty value, which reads as absent.

### Other

```bash
rcloud registry edit             # open the registry in $VISUAL / $EDITOR
rcloud configure                 # check rclone and initialize the registry
rcloud completion <shell>        # generate shell completions (bash, zsh, ...)
```

### Global options

Available on every subcommand:

| Flag                | Description                                         |
| ------------------- | --------------------------------------------------- |
| `-v`                | Verbosity: `-v` info, `-vv` debug, `-vvv` trace     |
| `-c`, `--config`    | Path to the config file (`.toml`)                   |
| `-r`, `--registry`  | Path to the registry file (`.json`)                 |
| `--rclone`          | Path to the `rclone` binary (`RCLONE_PATH` env var) |

---

## ⚙️ Configuration

rcloud keeps two files under your platform config directory by default (override
with `--config` / `--registry`):

- **`rcloud.toml`** — application settings: temp directory and TUI key
  bindings. Created from a built-in default on first run.
- **`registry.json`** — your remotes and path mappings. Reads are file-locked
  and writes are transactional (a failed write rolls back cleanly).

Example `rcloud.toml`:

```toml
[core]
# Directory for intermediate files created by hooks.
# Defaults to the system temp directory when unset.
# temp_path = "/tmp/rcloud"

[tui.keys]
quit  = ['q']
up    = ['k']
down  = ['j']
left  = ['h']   # go back / to parent
right = ['l']   # enter submenu / execute
```

---

## 🪝 Hooks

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

---

## 🏗️ Architecture

For the crate layout, request flow, sync engine, and hook pipeline, see
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

---

## 🛠️ Development

```bash
cargo build            # build
cargo test             # run unit + integration tests
cargo clippy           # lint
cargo doc --no-deps    # generate API docs
```

---

## 📄 License

Licensed under the [MIT License](https://opensource.org/licenses/MIT).

