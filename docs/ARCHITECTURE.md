# Architecture

rcloud is a CLI wrapper around [rclone](https://rclone.org/). It records
local ↔ remote path mappings, applies a configurable hook pipeline around each
transfer, and skips transfers whose content has not changed. rclone does the
actual network I/O; rcloud manages configuration, orchestration, and
transformation.

## Crate layout

```
src/
├── main.rs            # binary entry point -> cli::run::run
├── lib.rs             # library root and re-exports
├── cli/               # clap parsing, command wiring, output; the composition root
│   ├── parser.rs      # clap definitions (Cli, Commands, GlobalParameters)
│   ├── run.rs         # top-level dispatch and production_deps (the composition root)
│   ├── context.rs     # CommandContext<L> shared state (carries EngineDeps)
│   ├── macros.rs      # handler-import and context-construction macros
│   └── commands/      # remote / path / sync / registry / configure handlers
├── prompts/           # every inquire interaction
│   ├── adapters/      # InteractivePasswordProvider, PromptMetadataResolver (ports)
│   ├── pickers/       # path.rs, remote.rs, select.rs, tags.rs
│   ├── hooks/         # declare.rs (choose hooks), builder.rs, configs/ (setup of each hook)
│   └── cancel.rs      # is_cancelled
├── engine/            # push, pull, state on the remote; no UI dependency
│   ├── sync/          # push.rs, pull.rs, options.rs, check_hooks.rs, execute_hooks.rs
│   ├── remote/        # where a payload lives, its name, the state kept there
│   │   ├── location.rs  # RemoteLocation
│   │   ├── state.rs     # rcloud state (hash, user metadata) via the shape's location
│   │   ├── marker.rs    # the .rcloud.json marker of a per-file payload
│   │   ├── naming.rs    # compute_remote_filename and friends, over the payload shape
│   │   └── lookup.rs    # remote lookup and feature detection
│   ├── local/         # manifest.rs, diff.rs, fs_operations.rs
│   ├── status.rs      # PathStatus: what a path needs
│   ├── metadata.rs    # --metadata parsing and user metadata keys
│   └── deps.rs        # EngineDeps: runner, password, metadata resolver, storage dir
├── hooks/             # Hook trait impls and what they declare
│   ├── shape.rs       # PayloadShape, PayloadKind, StateLocation
│   ├── dependencies.rs# HookDependencies
│   ├── macros.rs      # register_hooks!, define_hook!
│   ├── hook_context.rs# HookContext, HookContextMetadata
│   ├── zip/           # Zstd compression (archive.rs, files.rs, tests.rs)
│   ├── encryption/    # AES-256-GCM
│   └── backup/        # rotated replicas
├── ports/             # RcloneRunner, PasswordProvider, MetadataResolver
├── rclone/            # ProcessRcloneRunner: the production RcloneRunner
├── config/            # persisted state and config types
│   ├── app.rs         # AppConfig (rcloud.toml)
│   ├── hook_config.rs # Hook trait, Hooks, HookExecType, register_hooks!
│   └── store/         # registry.rs (registry.json), remote.rs, path_config.rs
├── tui/               # ratatui/crossterm interactive UI
└── utils/             # hashing, directories, path expansion, logging
```

### Layers and the dependency rule

```
cli ──► prompts ──► engine ──► hooks ──► ports
 │         │           │         ▲          ▲
 │         │           └────► config        │
 └─────────┴──────────────► rclone ─────────┘   (rclone implements ports)
tui ─► same as cli
```

| Layer     | Holds                                                        | May depend on                    |
| --------- | ------------------------------------------------------------ | -------------------------------- |
| `ports`   | `RcloneRunner`, `PasswordProvider`, `MetadataResolver`       | `std`, `anyhow`                  |
| `hooks`   | Zip, Encryption, Backup, `Hook`, `HookContext`, `PayloadShape` | `ports`, `config`              |
| `config`  | registry, remotes, path config, app config                   | `std`, serde                     |
| `engine`  | push, pull, state, marker, manifest, remote location         | `hooks`, `config`, `ports`       |
| `rclone`  | `ProcessRcloneRunner`                                        | `ports`                          |
| `prompts` | inquire adapters and pickers                                 | `engine`, `ports`, `config`, `hooks` |
| `cli`     | clap, command wiring, output formatting, composition root    | everything                       |

`engine` and `ports` never import `clap`, `inquire`, `console`, `crossterm`,
`ratatui`, `crate::cli`, `crate::prompts` or `crate::tui`. The architecture test
(`tests/architecture/main.rs`) fails with the offending file and line when one
does. `utils` (logger, hashing, directories) is shared by every layer.

### Where a new feature goes

- **A new thing the engine needs from outside** (another tool to run, another
  question to ask): a trait in `ports`, an adapter in `rclone` or `prompts`, a
  field on `EngineDeps`, built in `cli::run::production_deps`. A test double goes
  in `tests/support`.
- **A new kind of payload on the remote**: a hook that declares it through
  `Hook::shape` (see [`HOOKS.md`](HOOKS.md)). The engine reads the shape and does
  not change.
- **A new way to show or ask**: `cli` or `tui` for output, `prompts` for
  questions. They call the engine with data and format what it returns.
- **New sync behavior** (a step in push or pull): `engine`, tested with
  `MockRcloneRunner` and a fixed metadata resolver (see `tests/engine`).

## Configuration and state

Two files, both under the platform config directory by default (overridable
with `--config` / `--registry`):

- **`rcloud.toml`** → [`AppConfig`]. Core settings (temp directory) and TUI key
  bindings. If missing, it is created from the embedded
  `assets/default_config.toml` (via `rust-embed`).
- **`registry.json`** → [`Registry`]. The mutable store of `remotes` and
  `paths`.

### Registry safety

Reads take an exclusive advisory file lock (`fs2`). Mutations go through
`Registry::tx`, which snapshots the in-memory state, applies the closure, and
saves; if the save fails, the snapshot is restored so a failed write leaves the
registry unchanged.

A [`Remote`] only references a remote already configured in `rclone` itself (by
name) — rcloud does not manage rclone's own config. A [`PathConfig`] maps a
local path to a remote path and carries: a content `hash` (for skip detection),
`tags` (for batch operations), and `hooks` split into `push` and `pull`
pipelines.

## Request flow

```
main -> cli::run::run
          ├── parse args (clap)
          ├── init logger
          ├── load AppConfig + Registry
          ├── build EngineDeps (the composition root)
          ├── build CommandContext
          └── dispatch:
               ├── subcommand -> handler (remote/path/sync/configure/completion)
               └── none       -> tui::run::run_tui
```

[`CommandContext<L>`] carries the loaded config, global flags, and the shared
registry behind `Arc`s, plus a generic `local` payload `L` for
command-specific arguments. `with_args` attaches typed arguments;
`with_registry` returns a locked guard. The `use_handlers!` and
`command_context!` macros cut boilerplate around importing handlers and building
contexts.

### Composition root

`cli::run::run` is the only place that builds the production collaborators:
`production_deps(rclone_path, storage_dir)` (in `src/cli/run.rs`) builds an
`EngineDeps` (`src/engine/deps.rs`) holding the `rclone` runner, the password provider, the metadata resolver and the
directory where manifests live. It travels in `CommandContext::deps`. Handlers
pass it down to `push`, `pull`, `status` and `path metadata`; none of them
builds its own, so tests hand the engine doubles and a temporary directory.

The TUI (`tui/`) presents the same operations as a navigable tree menu and,
when an action is selected, drops out of the alternate screen and calls the very
same handlers the CLI uses.

## Sync engine

Both directions live in `src/engine/`. The unit of work is a
single `PathConfig`; `sync` (no subcommand) simply filters paths by tag and loops
`sync_single` over each.

### Push (`push.rs`)

1. Hash the local content (`utils::Hash::hash_path`).
2. `force()` — unless `--force`, skip when the new hash matches the stored one.
3. Run push hooks in order via `execute_hooks`, threading a `HookContext`.
4. Compute the remote filename (`compute_remote_filename`) and rename the
   processed output if a hook changed the name.
5. Upload with `rclone` (`execute_rclone`: `copyto`/`copy` + `--checksum
   --transfers=8 --checkers=16`).
6. On success, persist the new hash via `Registry::tx`.

### Pull (`pull.rs`)

1. Download the remote content into a temp directory with `rclone`.
2. Run pull hooks in **reverse** order (undoing the push pipeline).
3. Hash the result; `force()` decides whether to skip. `--clean` clears the
   destination first.
4. Move the processed content to the local path and persist the new hash.

### Skip detection

`PathConfig.hash` stores the content hash of the last successful sync. On the
next run the freshly computed hash is compared; a match short-circuits the
transfer. `--force` bypasses this.

## Hook pipeline

Hooks are the extension point. A hook implements the [`Hook`] trait and
transforms `HookContext.path`. The [`register_hooks!`] macro wires each hook's
config/runtime types and metadata (filename impact, descriptions, shared-config
support) into `HookConfig`, and [`define_hook!`] generates the paired
config/runtime structs. Built-in hooks:

| Hook       | Push                       | Pull                    | Notes                                   |
| ---------- | -------------------------- | ----------------------- | --------------------------------------- |
| Zip        | Zstd compress (archive or one `.zst` per file) | Extract | `layout` Archive records `ZipChecksum` and appends `.zip`; Files keeps the name |
| Encryption | AES-256-GCM encrypt        | Decrypt                 | Per-file random salt; changes filename  |
| Backup     | Rotated local/remote copy  | Rotated copy            | Does not change the path                |

With layout Files the remote state (`rcloud-hash`, `rcloud-user-*`) is kept in a
`.rcloud.json` marker inside the remote directory instead of on every object
(see `src/engine/remote/marker.rs`), because push only refreshes the files it uploads.

The marker also says what the directory holds: `rcloud-payload` is `zip-files`
(or `zip-pool`, once that layout lands). The hook names it through
`PayloadShape::payload`; the engine only compares two strings. Pull fails on a
mismatch with the configured layout, and push fails unless `--force` is given.
A marker without the key declares nothing and is not compared; the next push
adds it.

See [`HOOKS.md`](HOOKS.md) for how to add one.

### Encryption format

Encrypted files use the layout:

```
[ MARKER (16) | SALT (16) | NONCE (12) | CIPHERTEXT ]
```

The password is verified against a stored Argon2 hash, then the AES key is
derived per file from the random 16-byte salt stored in the header. Because the
salt is random and per file, the same password produces a different key for
every file, and there is no global salt to precompute against.

## External dependency

rcloud shells out to the `rclone` binary (resolved from `--rclone`, the
`RCLONE_PATH` env var, or `rclone` on `PATH`). `configure` checks availability
by invoking `rclone version`. All transfers are delegated to rclone; rcloud
never talks to cloud providers directly.

[`AppConfig`]: ../src/config/app.rs
[`Registry`]: ../src/config/registry.rs
[`Remote`]: ../src/config/remote.rs
[`PathConfig`]: ../src/config/path_config.rs
[`CommandContext<L>`]: ../src/cli/context.rs
[`Hook`]: ../src/config/hook_config.rs
[`register_hooks!`]: ../src/hooks/macros.rs
[`define_hook!`]: ../src/hooks/macros.rs
