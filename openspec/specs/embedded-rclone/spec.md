# embedded-rclone Specification

## Purpose
Lets rcloud carry rclone inside its own binary, so it runs without an rclone installed on the system, while the default build keeps using the system rclone.

## Requirements

### Requirement: The embedded runner is opt-in at build time
rcloud SHALL be built to run rclone in-process only when the `embedded` cargo feature is enabled. Without the feature, rcloud SHALL build without Go or a C toolchain for rclone and SHALL keep running the external `rclone` as before.

#### Scenario: Default build
- **WHEN** rcloud is built without the `embedded` feature
- **THEN** the build needs neither Go nor network access for rclone, and rcloud runs the external `rclone`

#### Scenario: Embedded build
- **WHEN** rcloud is built with the `embedded` feature
- **THEN** rcloud runs rclone operations in-process and works on a machine with no `rclone` installed

### Requirement: The embedded rclone version is fixed
The rclone embedded in a build SHALL be the exact version recorded in the repository's Go module files, with module hashes verified, so two builds of the same commit embed the same rclone.

#### Scenario: Reproducible version
- **WHEN** the same commit is built twice with `embedded`
- **THEN** both binaries embed the same rclone version

#### Scenario: Missing Go toolchain
- **WHEN** the `embedded` feature is built and `go` is not available
- **THEN** the build fails with a message saying Go is required

### Requirement: Both runners behave the same for rcloud operations
Every rclone operation rcloud performs (transfer, metadata read, copy, remote listing, backend features, listing, file delete) SHALL give the same results and the same failures from the embedded runner as from the external one, using the user's existing rclone configuration and remotes.

#### Scenario: Existing remotes
- **WHEN** a user with remotes in their rclone config runs `rcloud sync path <ID> --direction push` with the embedded build
- **THEN** the transfer uses those remotes and completes as with the external runner

#### Scenario: Failed operation
- **WHEN** an embedded operation fails
- **THEN** the command fails with an error carrying rclone's message, as with the external runner
