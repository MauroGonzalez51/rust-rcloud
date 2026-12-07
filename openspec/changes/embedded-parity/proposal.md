# Proposal

## Why

`sync status` reports `remote_unknown` for several paths with the embedded build, while the external-rclone build reports `unchanged`. This exposes a wider risk: embedded RPC operations may not match the CLI operations they replace, so every runner operation needs a parity audit before the cause can be isolated.

## What Changes

- Inventory every operation exposed by the rclone runner and map its external CLI command, flags, environment, results, and errors to the embedded RPC method and parameters.
- Verify comparisons use the intended executables, the same effective rclone configuration and remotes, and compatible rclone versions.
- Test parity for transfers, metadata reads, copies, remote and backend discovery, listings, purge, file reads, and file deletion; include the directory metadata case behind the reported `sync status` mismatch.
- Audit transfer progress against the existing `transfer-progress` requirements, preserving intentional differences between runner modes.
- Correct confirmed behavior differences and add regression coverage for each affected operation.
- Keep runtime speed optimization out of scope; measure command duration separately from compilation if performance is evaluated.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `embedded-rclone`: Require every embedded operation to preserve the external CLI runner's observable results and failure behavior under equivalent configuration.

## Impact

Likely changes to `LibRcloneRunner`, the operation-level tests, and shared fixtures. Validation may need a controlled remote or isolated copies of the user's registry and rclone configuration; status can update the registry while detecting remote features.
