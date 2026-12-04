# Spec Delta

## ADDED Requirements

### Requirement: The embedded runner reports progress without a probe
With the embedded runner, a transfer in a terminal without `-v` SHALL show rcloud's own bar fed by the stats of the running transfer, and SHALL NOT perform the one-time readability check of rclone's output.

#### Scenario: Embedded push in a terminal
- **WHEN** `rcloud sync path <ID> --direction push` uploads in a terminal with the embedded build
- **THEN** a bar shows bytes done out of total with speed and ETA, advancing during the upload, with no readability check beforehand

#### Scenario: Embedded transfer without a terminal
- **WHEN** an embedded transfer runs with stderr not attached to a terminal, or with `-v`
- **THEN** no bar is drawn and a failure still ends the command with an error
