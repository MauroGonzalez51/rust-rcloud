# Spec Delta

## MODIFIED Requirements

### Requirement: Both runners behave the same for rcloud operations
Every rclone operation rcloud performs SHALL return the same observable results and failure behavior through the embedded runner and the external CLI runner when both use equivalent rclone configuration, remotes, and compatible rclone versions. This includes transfers, metadata reads, copies, remote discovery, backend feature discovery, listings, recursive purge, file reads, and file deletion.

#### Scenario: Existing remotes
- **WHEN** a user with remotes in their rclone config runs `rcloud sync path <ID> --direction push` with the embedded build
- **THEN** the transfer uses those remotes and completes as with the external runner

#### Scenario: Metadata and listing operations
- **WHEN** metadata, remote discovery, backend features, or directory listings are read for the same remote state through either runner
- **THEN** both runners return equivalent metadata and entries, including for files, directories, missing paths, and remotes with no metadata

#### Scenario: Transfer and file operations
- **WHEN** the same transfer, copy, recursive purge, file read, or file deletion is performed through either runner
- **THEN** both runners produce equivalent remote contents, return values, and documented non-fatal failure behavior

#### Scenario: Sync status from matching state
- **WHEN** `sync status` checks the same local path, registry state, and remote payload through either runner
- **THEN** both builds report the same status and sync action, including when metadata is stored on files inside a remote directory

#### Scenario: Failed operation
- **WHEN** an embedded operation fails
- **THEN** the command fails or returns its documented non-fatal result with behavior equivalent to the external runner, preserving rclone's error where the contract exposes it
