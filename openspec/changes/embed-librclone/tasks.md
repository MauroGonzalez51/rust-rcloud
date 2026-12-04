## 1. Workspace and crate

- [x] 1.1 Convert root `Cargo.toml` to a workspace with member `rclone` and a `[workspace.dependencies]` table; point shared dependencies of `rcloud` at it
- [x] 1.2 Make `rclone/` the `rcloud-librclone` package (done via `cargo new`), with `go.mod`/`go.sum` requiring `github.com/rclone/rclone` v1.76.0
- [x] 1.3 Write `rclone/build.rs`: no-op without the `embedded` feature; with it, check `go` is present, run `go build --buildmode=c-archive` into `OUT_DIR`, emit link directives and `rerun-if-changed`
- [x] 1.4 Write the FFI and safe wrapper in `rclone/src/lib.rs` (`initialize`, `rpc`, string freeing, `RpcError`)
- [x] 1.5 Smoke test: `sync/copy` between two temp dirs through `rpc`; record the binary size delta

## 2. Port without ExitStatus

- [x] 2.1 Add a port-owned transfer outcome type and make `RcloneRunner::transfer` return it; remove process wording from the port docs
- [x] 2.2 Adapt `ProcessRcloneRunner` and the test doubles
- [x] 2.3 Update `src/engine/sync/{upload,pull,push}.rs` callers; run the full test suite on the default build

## 3. Embedded runner

- [x] 3.1 Add the `embedded` feature to `rcloud` (default off) depending on `rcloud-librclone/embedded`
- [x] 3.2 Implement `LibRcloneRunner` in `src/rclone/` for every `RcloneRunner` method, confirming RPC method names against rclone v1.76.0
- [x] 3.3 Drive `TransferObserver`/`TransferProgress` from `job/status` and `core/stats` for async transfers, with no readability probe
- [x] 3.4 Select the runner in `src/lib.rs` by `cfg(feature = "embedded")`
- [x] 3.5 Tests: same port scenarios against both runners (existing remotes, failed operation, progress, no terminal, `-v`)

## 4. Verification and docs

- [x] 4.1 Check Ctrl-C handling and terminal restore with the Go runtime in-process
- [x] 4.2 Try the `embedded` build on other targets; only the host was available, so `build.rs` now refuses cross builds with a clear message and `embedded` stays off in `dist-workspace.toml`
- [x] 4.3 Document the `embedded` feature, its Go/C requirements and the version bump procedure in the README
