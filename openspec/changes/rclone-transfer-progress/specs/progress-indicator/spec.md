## RENAMED Requirements
- FROM: `### Requirement: Transfers keep rclone's own progress`
- TO: `### Requirement: Transfers show the bar or rclone's own progress`

## MODIFIED Requirements

### Requirement: Transfers show the bar or rclone's own progress
During a transfer (`sync path` and batch `sync` push or pull), the progress SHALL
be rcloud's bar when rclone's progress can be read and a bar may be drawn, and
rclone's own progress otherwise. The indicator for silent waits (spinner and
counter) SHALL NOT be drawn during a transfer.

#### Scenario: Push
- **WHEN** `rcloud sync path <ID> --direction push` uploads
- **THEN** the progress shown is either rcloud's bar or rclone's own, never both and never the spinner of the silent waits
