## ADDED Requirements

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
