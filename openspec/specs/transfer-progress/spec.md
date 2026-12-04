# transfer-progress Specification

## Purpose
Shows the progress of a transfer (`sync path` and batch `sync`) as a bytes bar of rcloud's own, drawn from the stats rclone reports as JSON. rclone's progress is only used after a one-time check that it is readable; otherwise, without a terminal, or with `-v`, the transfer keeps rclone's own display.

## Requirements

### Requirement: A transfer shows rcloud's own bar when rclone's progress can be read
When a transfer starts in a terminal without `-v`, and rclone has been verified to
report progress in a form rcloud can read, the transfer SHALL show a bar of its own
with bytes done out of total, speed and estimated time, updated while the transfer
runs, and SHALL NOT show rclone's own progress display. The bar SHALL be removed
when the transfer ends.

#### Scenario: Push in a terminal
- **WHEN** `rcloud sync path <ID> --direction push` uploads in a terminal and rclone's progress can be read
- **THEN** a bar shows bytes done out of total with speed and ETA, advancing during the upload, and rclone's own display is not shown

### Requirement: rclone's progress is verified before it is used
Before the first transfer of a run, rcloud SHALL check that the installed rclone
reports progress as readable stats, using a tiny temporary transfer, and SHALL
remember the result for the rest of the run. The progress SHALL only be used when
the check found stats with numeric bytes done and bytes total.

#### Scenario: rclone gives readable stats
- **WHEN** the check transfers a tiny file and rclone prints stats with numeric `bytes` and `totalBytes`
- **THEN** transfers of that run use rcloud's bar

#### Scenario: rclone does not give readable stats
- **WHEN** the check finds no stats line, or one without numeric `bytes` and `totalBytes`
- **THEN** transfers of that run behave as before, with rclone's own progress

### Requirement: Without a verified bar, transfers behave as before
When the check failed, when stderr is not a terminal, or with `-v`, a transfer
SHALL run with rclone's own progress and its output passed through, exactly as it
did before this capability.

#### Scenario: Pipe or CI
- **WHEN** a transfer runs with stderr not attached to a terminal
- **THEN** rclone's own progress and output are used and no bar is drawn

#### Scenario: Verbose
- **WHEN** a transfer runs with `-v`
- **THEN** rclone's own progress and output are used and no bar is drawn

### Requirement: rclone's problems are still shown while the bar is used
While the bar is shown, rclone's warning and error messages SHALL be shown as log
lines on stderr, and any line that is not a stats line SHALL be shown rather than
dropped. A failed transfer SHALL still end the command with an error.

#### Scenario: Transfer fails
- **WHEN** rclone reports an error while the bar is shown
- **THEN** the error message is shown as a log line, the bar is removed and the command fails

### Requirement: The embedded runner reports progress without a probe
With the embedded runner, a transfer in a terminal without `-v` SHALL show rcloud's own bar fed by the stats of the running transfer, and SHALL NOT perform the one-time readability check of rclone's output.

#### Scenario: Embedded push in a terminal
- **WHEN** `rcloud sync path <ID> --direction push` uploads in a terminal with the embedded build
- **THEN** a bar shows bytes done out of total with speed and ETA, advancing during the upload, with no readability check beforehand

#### Scenario: Embedded transfer without a terminal
- **WHEN** an embedded transfer runs with stderr not attached to a terminal, or with `-v`
- **THEN** no bar is drawn and a failure still ends the command with an error
