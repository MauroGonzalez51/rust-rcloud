# sync-batch Specification

## Purpose
TBD - created by archiving change chain-commands-via-stdin. Update Purpose after archive.

## Requirements

### Requirement: Batch sync needs a terminal to ask the direction
`rcloud sync` without a subcommand SHALL ask the direction of each path it syncs.
When no terminal is available to ask, it SHALL fail before syncing any path,
with an error that names `rcloud sync path <ID> --direction` as the way to sync
unattended.

#### Scenario: No terminal
- **WHEN** `rcloud sync --path-id <ID>` runs with stderr not attached to a terminal
- **THEN** it fails before syncing anything and the error mentions `sync path` with `--direction`

#### Scenario: Terminal with piped ids
- **WHEN** ids arrive on stdin and a terminal is available
- **THEN** the direction of each path is asked on that terminal

### Requirement: Batch sync reports failures in its exit code
When any path of a batch sync fails, `rcloud sync` SHALL finish with a non-zero
exit code and an error stating how many paths failed. Paths that succeeded SHALL
stay synced. A batch where every path succeeds SHALL exit with success.

#### Scenario: One path fails
- **WHEN** a batch syncs three paths and one fails and the user chooses to continue
- **THEN** the other two are synced and the command exits with a non-zero code reporting 1 failed path

#### Scenario: All succeed
- **WHEN** every path of a batch syncs
- **THEN** the exit code is 0
