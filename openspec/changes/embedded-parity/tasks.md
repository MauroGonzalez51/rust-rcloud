# Tasks

## 1. Establish a controlled parity baseline

- [ ] 1.1 Build an isolated fixture that runs both runners with equivalent effective configuration, remotes, and compatible rclone versions; verify the selected binaries, config paths, remotes, and metadata support without exposing credentials.
- [ ] 1.2 Reproduce the status case for a directory with `rcloud-hash` on a child object and for a single-object path; compare metadata reads and `sync status` results, and verify a focused regression test captures the outcome.
- [ ] 1.3 Complete the operation matrix for all nine `RcloneRunner` methods, documenting CLI invocation, RPC method and parameters, flags, environment, return mapping, and failure semantics in `design.md`; verify each trait method has a matrix entry.

## 2. Audit read and discovery operations

- [ ] 2.1 Compare metadata, remote discovery, backend features, and listings across both runners for supported, missing, empty, and metadata-free cases; correct confirmed differences and verify focused differential tests pass.

## 3. Audit transfer and remote mutation operations

- [ ] 3.1 Compare file and directory transfers, metadata and overwrite behavior, and `copy_to` results and remote side effects; correct confirmed differences and verify differential tests pass.
- [ ] 3.2 Compare recursive purge, file reads, and file deletion, including missing paths and documented non-fatal failures; correct confirmed differences and verify differential tests pass.

## 4. Check transfer progress behavior

- [ ] 4.1 Compare both runner modes with the `transfer-progress` requirements; preserve intentional differences and verify focused progress tests cover the expected behavior.

## 5. Verify integrated behavior

- [ ] 5.1 Run the full `rcloud` test suite with and without `embedded`, then run formatting and Clippy for each changed Rust package and verify both build modes pass.
