# rcloud

A powerful CLI wrapper for [rclone](https://rclone.org/) that simplifies cloud storage synchronization with support for hooks, tags, and automated workflows.

[![Release](https://img.shields.io/github/v/release/MauroGonzalez51/rust-rcloud)](https://github.com/MauroGonzalez51/rust-rcloud/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

---

## Features

- **Bidirectional Sync**: Push and pull files/directories to/from cloud storage
- **Hook System**: Apply transformations (compression, encryption, etc.) before syncing
- **Tag-Based Organization**: Group paths by tags for batch operations
- **Transaction Safety**: Automatic rollback on configuration errors
- **Compression Support**: Built-in ZIP compression with exclusion patterns
- **Hash Verification**: Skip unchanged content automatically
- **Interactive CLI**: Intuitive prompts for configuration
- **Registry Management**: JSON-based configuration with file locking

---

## Installation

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

## Prerequisites

rcloud drives the [`rclone`](https://rclone.org/downloads/) binary; it does not
talk to cloud providers directly. Before using rcloud:

1. Install `rclone` and make sure it is on your `PATH` (or point rcloud at it
   with `--rclone` / the `RCLONE_PATH` environment variable).
2. Configure your remotes in rclone itself (`rclone config`). rcloud references
   those remotes by name.

### Without an rclone install (embedded build)

rcloud can carry rclone inside its own binary, so nothing needs installing.
Build it with the `embedded` feature:

```bash
cargo build --release --features embedded
```

This needs [Go](https://go.dev/dl/) and a C compiler, plus network access on the
first build to fetch rclone's Go modules. The embedded rclone version is the one
in `rclone/go.mod`; to bump it run `go get github.com/rclone/rclone@<version>`
in `rclone/`, commit `go.mod` and `go.sum`, and rebuild. It builds only for the
machine it runs on (no cross-compiling), and the binary grows to about 90 MB.
Your remotes still come from your rclone config. Without the feature, rcloud
keeps using the `rclone` binary as described above.

**Experimental:** The embedded feature is not fully polished yet. Its behavior
is still being checked against the external `rclone` CLI, so differences may
exist. Use the default build if you need the more established path.

Verify your setup at any time:

```bash
rcloud configure
```

---

## Quick Start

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

## Documentation

- [Commands](docs/COMMANDS.md): remotes, paths, sync, global options
- [Output](docs/OUTPUT.md): `--output json`, short ids, stdout vs stderr
- [Configuration](docs/CONFIGURATION.md): `rcloud.toml` and the registry
- [Hooks](docs/HOOKS-USAGE.md): Zip layouts, Encryption, Backup; [writing a hook](docs/HOOKS.md)
- [Architecture](docs/ARCHITECTURE.md): crate layout and sync engine

---

## Development

```bash
cargo build            # build
cargo test             # run unit + integration tests
cargo clippy           # lint
cargo doc --no-deps    # generate API docs
```

---

## License

Licensed under the [MIT License](https://opensource.org/licenses/MIT).

