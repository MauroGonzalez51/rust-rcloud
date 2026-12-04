# cli-output Specification

## Purpose
Gives every command that prints data the same contract: data only on stdout, a global `--output` flag (`text` or `json`), one aligned text shape with the id first, short ids in text and full ids in JSON, and fixed JSON fields per command. It makes commands that only print data usable as input for commands that take data.

## Requirements

### Requirement: Data goes to stdout, everything else to stderr
Every command that prints data SHALL write only that data to stdout. Logs,
warnings, errors and prompts SHALL go to stderr. A command with nothing to
print SHALL leave stdout empty in `text` output and print `[]` in `json` output.

#### Scenario: Empty remote list
- **WHEN** `rcloud remote list` runs with no remotes configured
- **THEN** the no-remotes warning is written to stderr and stdout is empty

#### Scenario: Empty list as JSON
- **WHEN** `rcloud path list --output json` runs with no paths configured
- **THEN** stdout is exactly `[]` and the notice is written to stderr

### Requirement: Global output format flag
The CLI SHALL accept a global `--output <text|json>` flag, valid on every
command, defaulting to `text`. Any other value SHALL be rejected as a usage
error.

#### Scenario: JSON output
- **WHEN** `rcloud sync status --output json` runs
- **THEN** stdout is a single JSON array holding one object per path and nothing else

#### Scenario: Invalid value
- **WHEN** `rcloud path list --output yaml` runs
- **THEN** the command fails with a usage error and exit code other than 0

### Requirement: Shared text shape
In `text` output, the commands `path list`, `remote list`, `sync status`,
`sync diff` and `path metadata` SHALL print one record per line in the same
column order: the record id, then what the record is about, then its state and
details. Columns SHALL be aligned. Records with nested entries (`sync diff`,
`path metadata`) SHALL print the record line followed by its entries indented
by two spaces. Color SHALL only be used when stdout is a terminal.

#### Scenario: Path list shows the id
- **WHEN** `rcloud path list` runs with one path configured
- **THEN** its line starts with the path id, followed by `<local> -> <remote>`, the hook count and the tags

#### Scenario: Same order across commands
- **WHEN** `path list`, `remote list` and `sync status` print records
- **THEN** each line starts with the record id in all three

#### Scenario: No color in a pipe
- **WHEN** stdout is not a terminal
- **THEN** the output contains no ANSI escape codes

### Requirement: Short ids in text output
In `text` output, record ids SHALL be shown as the first 8 characters of the
id. In `json` output the id SHALL always be the full id.

#### Scenario: Short id
- **WHEN** `rcloud path list` runs and a path has id `42e3839a-3711-4bfc-81fa-3ba0f0e2c979`
- **THEN** its line starts with `42e3839a`

#### Scenario: JSON keeps the full id
- **WHEN** the same path is listed with `--output json`
- **THEN** its `id` is `42e3839a-3711-4bfc-81fa-3ba0f0e2c979`

### Requirement: Stable JSON records
In `json` output, each record SHALL be an object whose field names are fixed by
this capability. `path list` records SHALL have `id`, `local_path`,
`remote_path`, `remote_id`, `hooks` (count) and `tags`. `remote list` records
SHALL have `id`, `name`, `provider` and `metadata` (`"yes"`, `"no"` or
`"unknown"`). `sync status` records SHALL have `id`, `local_path`,
`remote_path`, `status` and `action`. `sync diff` records SHALL have `id`,
`local_path`, `baseline` (boolean), `error` (string or null) and `changes`, an
array of `{kind, file}`. `path metadata` records SHALL have `id`, `remote_path`
and `metadata` (an object of key to value). `remote ls` SHALL print an array of
strings.

#### Scenario: Sync status record
- **WHEN** a path has local changes and `rcloud sync status --output json` runs
- **THEN** its object has `"status":"local_changed"` and `"action":"push"`

#### Scenario: Diverged path has no action
- **WHEN** both sides changed since the last sync
- **THEN** the object has `"status":"diverged"` and `"action":null`

### Requirement: Sync status values
The `status` field SHALL be one of `unchanged`, `local_changed`,
`remote_changed`, `diverged`, `never_synced`, `local_missing`,
`remote_unknown`, or `error`. The `action` field SHALL be `push` for
`local_changed` and `never_synced`, `pull` for `remote_changed` and
`local_missing`, and `null` otherwise.

#### Scenario: Never synced
- **WHEN** a path has no recorded sync
- **THEN** its `status` is `never_synced` and its `action` is `push`

#### Scenario: Per-path error
- **WHEN** inspecting one path fails
- **THEN** its object has `"status":"error"`, `"action":null` and an `error` string, and the other paths are still reported

### Requirement: Logs never go to stdout
The logger SHALL write every level, including success, info, debug and trace, to
stderr. stdout SHALL carry only the data of the command, whatever the verbosity.

#### Scenario: Verbose JSON
- **WHEN** `rcloud path list --output json -vvv` runs
- **THEN** stdout parses as JSON and the debug lines are on stderr

### Requirement: A selection that needs a terminal says what to pass
When a command needs to ask the user to choose and no terminal is available, it
SHALL fail with an error that names what to pass instead (`--path-id` or
`--tags` for `sync status` and `sync diff`; the id option for `path metadata`
and `remote ls`), not the terminal error of the prompt library.

#### Scenario: Status without a terminal
- **WHEN** `rcloud sync status` runs with no `--path-id`, no `--tags` and no terminal
- **THEN** it fails with an error that tells to pass `--path-id` or `--tags`

#### Scenario: Status with a terminal
- **WHEN** the same command runs in a terminal
- **THEN** the multi-select of paths is shown as before
