# Proposal

## Why

rcloud depends on an `rclone` binary installed on the system: it spawns it per operation and parses its stderr JSON log for progress. That forces users to install and version-match rclone, and costs a process spawn plus a one-time progress probe per run. rclone ships `librclone`, an official C-callable RPC API, so rcloud can carry rclone inside its own binary. The only Rust crate for it (`librclone-sys`) was last released in 2025-02 and pins rclone v1.69.0 (system has v1.76.0), so rcloud owns the build instead.

## What Changes

- Root `Cargo.toml` becomes a Cargo workspace (`rcloud` plus the new crate) with `[workspace.dependencies]` so shared dependencies are declared once.
- New workspace crate `rclone/` (package `rcloud-librclone`): `build.rs` runs `go build --buildmode=c-archive` on `github.com/rclone/rclone/librclone`, with the rclone version fixed by the crate's own `go.mod`/`go.sum` (rclone v1.76.0, modules downloaded at build time), links the archive, and exposes a safe `rpc(method, json)` wrapper over `RcloneInitialize`/`RcloneRPC`/`RcloneFreeString`/`RcloneFinalize`. It knows nothing about rcloud's domain.
- New cargo feature `embedded` on `rcloud` (default **off**). Without it, rcloud builds without Go and keeps using the external `rclone` through `ProcessRcloneRunner`. With it, rcloud runs rclone in-process through a new `LibRcloneRunner`.
- **BREAKING (internal)**: the `RcloneRunner` port stops exposing `std::process::ExitStatus` (and process-shaped wording); `transfer` returns an outcome type owned by the port. Callers in `src/engine/` and `src/hooks/` are updated.
- Progress for embedded transfers comes from RPC (`_async` job plus `job/status` and `core/stats` polling) instead of parsing stderr; no startup probe is needed.

## Capabilities

### New Capabilities
- `embedded-rclone`: build-time embedding of rclone as a library behind the `embedded` feature, the version pin, the default (feature off) behavior, and that the same `RcloneRunner` operations work with either runner.

### Modified Capabilities
- `transfer-progress`: with the embedded runner, the bar is fed by rclone's RPC stats and the readability probe does not apply; external-runner behavior is unchanged.

## Impact

- Code: `Cargo.toml` (workspace), new `rclone/` crate (`build.rs`, `go.mod`, `go.sum`, `src/lib.rs`), `src/ports/mod.rs` (port signature), `src/rclone/` (new `LibRcloneRunner`), `src/engine/sync/upload.rs` and other `transfer` callers, `src/lib.rs` wiring.
- Build: `embedded` requires `go` and a C compiler, plus network on the first build (Go module cache). Default builds are unaffected.
- Distribution: cargo-dist targets (musl, aarch64, `x86_64-pc-windows-msvc`) need cgo cross-compilation; the feature stays off in dist until each target is proven. Binary grows by tens of MB when enabled.
- Risks: Go runtime signal handlers vs crossterm/ratatui, two runtimes in one process, Windows MSVC linking a Go c-archive.
