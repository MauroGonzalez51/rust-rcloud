# progress-indicator Specification

## Purpose
Shows that a command is working while it waits on rclone calls that print nothing by themselves (a counter in `sync status`, a spinner in `path metadata`, `remote ls` and remote feature detection). It draws on stderr only when stderr is a terminal, stays hidden with `-v`, and leaves transfers to rclone's own progress.

## Requirements

### Requirement: Waits on rclone are shown
A command that waits on an `rclone` call that shows nothing by itself SHALL show
that it is working while it waits: `sync status` a counter of paths done out of
paths to check, and `path metadata`, `remote ls`, the feature detection of
`remote add`, `remote update` and `sync path` a spinner with a short text. The
indicator SHALL be removed when the wait ends, leaving no line behind.

#### Scenario: Status counter
- **WHEN** `rcloud sync status` checks 7 paths in a terminal
- **THEN** a counter shows how many paths are done out of 7 and advances as each finishes, and it is gone when the output is printed

#### Scenario: Spinner while reading metadata
- **WHEN** `rcloud path metadata` waits on the remote in a terminal
- **THEN** a spinner with a short text is shown until the metadata is printed

### Requirement: Transfers show the bar or rclone's own progress
During a transfer (`sync path` and batch `sync` push or pull), the progress SHALL
be rcloud's bar when rclone's progress can be read and a bar may be drawn, and
rclone's own progress otherwise. The indicator for silent waits (spinner and
counter) SHALL NOT be drawn during a transfer.

#### Scenario: Push
- **WHEN** `rcloud sync path <ID> --direction push` uploads
- **THEN** the progress shown is either rcloud's bar or rclone's own, never both and never the spinner of the silent waits

### Requirement: The indicator only draws on a terminal
The indicator SHALL be drawn on stderr, never on stdout, and only when stderr is
a terminal. With stderr redirected, in a pipe, in cron or in CI, nothing SHALL be
drawn. While the interactive TUI has the terminal in raw mode, nothing SHALL be
drawn.

#### Scenario: Redirected stderr
- **WHEN** `rcloud sync status --output json 2>err.log` runs
- **THEN** stdout holds only the JSON and `err.log` holds no indicator

### Requirement: Logs win over the indicator
When verbosity is raised with `-v`, the indicator SHALL NOT be drawn.

#### Scenario: Verbose
- **WHEN** `rcloud sync status -v` runs in a terminal
- **THEN** no counter is drawn and the log lines are printed
