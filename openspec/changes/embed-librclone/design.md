# Design

## Context

rcloud talks to rclone only through the `RcloneRunner` port (`src/ports/mod.rs`); `ProcessRcloneRunner` (`src/rclone/mod.rs`) is the single implementation and spawns the binary. Progress already goes through `TransferObserver`/`TransferProgress`, which the runner drives, so the engine never sees how stats arrive. Callers of `transfer` are `src/engine/sync/{upload,pull,push}.rs`. `transfer` returns `std::process::ExitStatus`, which an in-process runner cannot produce. See proposal.md for motivation.

librclone exposes four C functions over rclone's `rc` API (`RcloneInitialize`, `RcloneRPC(method, json) -> (out, status)`, `RcloneFreeString`, `RcloneFinalize`), built with `go build --buildmode=c-archive`.

## Goals / Non-Goals

**Goals:**
- One binary with rclone inside, opt-in via `embedded`, default build untouched.
- Same `RcloneRunner` semantics from either runner.
- Reproducible, easy-to-bump rclone version.

**Non-Goals:**
- Removing `ProcessRcloneRunner` or making `embedded` the default.
- Bundling a rclone binary (`include_bytes!`) as an alternative path.
- Wrapping the whole rclone RPC surface; only what the port needs.
- Enabling `embedded` in cargo-dist releases (decided after the cross-compile spike).

## Decisions

**Workspace with `rclone/` as a leaf crate.** Root `Cargo.toml` gets `[workspace]` with `members = ["rclone"]` and `[workspace.dependencies]` for crates both packages use (`serde_json`, `thiserror`, ...), so versions live in one place. `rcloud-librclone` has no dependency on `rcloud`; dependency flows one way. Alternative: a module inside `src/`: rejected, since `build.rs`, `go.mod` and the C link step would pollute the main crate and the feature gate could not exclude them.

**Version pin via `go.mod`/`go.sum` (V1).** The crate commits `go.mod` requiring `github.com/rclone/rclone v1.76.0` and `go.sum`; `build.rs` runs `go build -buildmode=c-archive` on `github.com/rclone/rclone/librclone`, which Go resolves and hash-verifies from the module cache, downloading on first build. Bumping is one `go get` plus a commit. Alternatives: git submodule or vendored sources (V2): rejected for repo size and the crates.io 10 MB limit; the existing `librclone-sys` crate: rejected, unmaintained and pinned to v1.69.0.

**`build.rs` is a no-op without the feature.** The crate's own `embedded` gating means a default `cargo build` never invokes Go. With the feature, a missing `go` produces a clear error; the build emits `cargo:rerun-if-changed` for `go.mod`, `go.sum` and `build.rs`.

**Safe wrapper owns the FFI.** `rcloud-librclone` exposes `initialize()` once (guarded), `rpc(method, &Value) -> Result<Value, RpcError>`, and frees every returned C string. rclone's non-200 status becomes an `RpcError` carrying rclone's `error` text. `unsafe` stays inside this crate.

**Port drops `ExitStatus`.** `transfer` returns a port-owned outcome (only whether it succeeded; the runner logs rclone's own messages) instead of `ExitStatus`; callers keep checking success exactly as they do now (`anyhow::ensure!`). `ProcessRcloneRunner` maps its `ExitStatus` into it. Alternative: fabricating an `ExitStatus` in the embedded runner: rejected, platform-specific and dishonest.

**`LibRcloneRunner` maps port methods to RPC.** `transfer` to `sync/copy` or `operations/copyfile` by whether the source is a file; `metadata` to `operations/list` with metadata; `copy_to` likewise; `list_remotes` to `config/listremotes` and `config/get`; `features` to `operations/fsinfo`; `list` to `operations/list`; `purge` to `operations/purge`; `delete_file` to `operations/deletefile`; `read_file` to `operations/copyfile` into memory or `operations/cat`-equivalent. Exact method names are confirmed against rclone v1.76.0's `rc` docs during implementation. The fixed transfer settings (`--checksum --transfers=8 --checkers=16`) become `_config` values on the call; metadata and overwrite map to `_config` fields too.

**Progress by polling a job.** Transfers run with `_async: true` and a `_group`; the runner polls `job/status` for completion and `core/stats` for `bytes`/`totalBytes`, forwarding them to `TransferProgress::update` through the existing `TransferObserver`. No readability probe. Without a bar (no terminal, `-v`), it only waits on `job/status`.

**Wiring.** `src/lib.rs` constructs `LibRcloneRunner` under `#[cfg(feature = "embedded")]` and `ProcessRcloneRunner` otherwise; the rest of rcloud only sees the port.

## Risks / Trade-offs

- [cgo cross-compile in cargo-dist (musl, aarch64, `x86_64-pc-windows-msvc`)] → feature stays off in dist. The build script only builds for the host (it stops with a message when `TARGET` differs from `HOST`), so enabling it per target means building on a native runner. Only the host target could be tried in the spike (no musl, aarch64 or mingw toolchains available). Windows MSVC cannot link Go's GNU-format archive, so Windows would need the `-gnu` target.
- [Go runtime installs signal handlers that can collide with crossterm/ratatui] → verify Ctrl-C and terminal restore in a spike; if needed, init librclone with signal handling constrained before the TUI starts.
- [Binary grows; two runtimes] → accepted for opt-in. Measured in the spike: a stripped release binary with only the librclone smoke tests is 93 MB (rclone with all backends), against 9.8 MB for rcloud today.
- [First build needs network and a large Go module cache] → documented; CI caches `GOMODCACHE`.
- [`ExitStatus` removal touches every transfer caller] → mechanical, covered by existing tests through the port.
- [rclone's rc method names/params drift between versions] → pinned version plus a smoke test per mapped method.

## Migration Plan

1. Workspace and `rclone/` crate with a `sync/copy` smoke test; record binary size and CI findings.
2. Port change (`ExitStatus` out), `ProcessRcloneRunner` adapted, all tests green on the default build.
3. `LibRcloneRunner` and progress under `embedded`; tests run against both runners where possible.
4. Decide dist enablement per target afterwards.

Rollback: the feature is off by default, so reverting means not enabling it; step 2 is the only change that affects default builds.
