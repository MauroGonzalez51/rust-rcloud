# Design

## Context

See `proposal.md` for the reported `sync status` mismatch and motivation. `RcloneRunner` defines nine operations. `ProcessRcloneRunner` invokes rclone CLI commands; `LibRcloneRunner` invokes different RPC methods for the same operations. Existing tests exercise runner behavior, but do not compare the two implementations across a shared operation matrix.

The current directory-metadata hypothesis is unconfirmed. The audit must first establish that both runs use the intended executable, equivalent rclone configuration and remotes, and compatible rclone versions.

## Goals / Non-Goals

**Goals:**

- Compare every `RcloneRunner` operation's inputs, options, effective configuration, outputs, side effects, and error handling.
- Reproduce the reported status mismatch with an isolated fixture and determine whether metadata lookup, configuration, executable selection, or another operation causes it.
- Correct confirmed parity defects and add focused regression tests.
- Check embedded transfer progress against the existing `transfer-progress` specification.

**Non-Goals:**

- Audit every command available in the standalone rclone CLI; scope is the operations rcloud invokes through `RcloneRunner`.
- Change the `RcloneRunner` contract, rclone version policy, or configuration format without a separately justified requirement.
- Optimize build time or runtime speed. Compilation duration is not a measure of command performance.

## Decisions

### Build an operation matrix before changing behavior

For each trait method, record the external CLI invocation and the embedded RPC method, parameters, flags, environment, return mapping, and failure behavior:

| Operation | External CLI path | Embedded RPC path |
| --- | --- | --- |
| Transfer | `copyto` for files or `copy` for directories, with transfer flags and metadata | `operations/copyfile` or `sync/copy`, with RPC config |
| Metadata | `lsjson --metadata`, reading the first result | `operations/stat` with metadata enabled |
| Copy | `copyto` | `operations/copyfile` |
| Remote discovery | `listremotes --long` | `config/listremotes` and `config/get` |
| Backend features | `backend features` | `operations/fsinfo` |
| Listing | `lsf` | `operations/list` |
| Recursive purge | `purge` with Drive trash disabled | `operations/purge`, including Drive-specific handling |
| File read | `cat` | `operations/copyfile` to a temporary file |
| File deletion | `deletefile` | `operations/deletefile` |

Include success, missing-object, empty-result, and failure cases where each operation's contract defines them. Compare user-visible results, remote side effects, and non-fatal error handling, not merely whether an RPC call succeeds.

### Isolate runner differences from environment differences

Use temporary test configuration and remote data. Record the executable paths, effective config paths, configured remotes, and versions for both modes. For differential tests, use an external CLI compatible with the version pinned in the Go module so version drift does not masquerade as an embedded API difference. Test any custom executable or config behavior separately.

### Test directory metadata and status explicitly

Use a remote directory containing a known object with `rcloud-hash`. Compare the external metadata result, embedded metadata result, and final `sync status` classification for the same registry and local content. Include a single-object path and a directory whose hash metadata is on a child object. This tests the reported hypothesis without treating it as proven.

### Preserve documented runner and progress contracts

Use the `RcloneRunner` trait documentation as the contract for missing paths, false/empty/`None` results, and non-fatal deletion failures. Check transfer progress against `transfer-progress`; do not require identical internal polling or progress cadence when the existing specification permits different mechanisms.

## Risks / Trade-offs

- [A backend may not support metadata or Drive-specific behavior] → Use a controlled fixture that supports the feature under test, and report unsupported cases separately rather than treating them as parity failures.
- [A real-user config or registry may contain secrets or be modified by status feature detection] → Keep automated tests isolated; use copies for manual reproduction and never log configuration values or credentials.
- [A locally installed CLI may differ from the embedded version] → Record versions and separate version differences from runner implementation differences.

## Migration Plan

No configuration or data migration is expected. Changes should be limited to runner behavior and regression tests; revert the affected runner implementation if validation finds a regression.
