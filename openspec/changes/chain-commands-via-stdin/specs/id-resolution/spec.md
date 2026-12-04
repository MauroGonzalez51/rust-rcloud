## ADDED Requirements

### Requirement: Path ids can be read from stdin
`--path-id` on `sync`, `sync status` and `sync diff` SHALL accept the value `-`,
meaning the path ids are read from stdin, separated by any whitespace. It SHALL
be combinable with literal `--path-id` values and with `--tags`, and stdin SHALL
be read at most once however many times `-` is given. Each id read SHALL be
resolved like an id typed on the command line, so a full id and a unique prefix
both work, and an unknown, ambiguous or too short one fails before anything runs.

#### Scenario: Ids piped in
- **WHEN** `printf 'ab12cd34\n42e3\n' | rcloud sync status --path-id -` runs and both resolve to paths
- **THEN** the command reports exactly those two paths

#### Scenario: Mixed with a literal id
- **WHEN** `echo 42e3 | rcloud sync diff --path-id ab12cd34 --path-id -` runs
- **THEN** the command uses both paths

#### Scenario: An id from stdin is unknown
- **WHEN** stdin carries an id that matches no path
- **THEN** the command fails with the not-found error and no path is processed

### Requirement: Empty stdin is a no-op
When `--path-id -` is given and stdin carries no ids, the command SHALL do
nothing, print a notice on stderr, and exit with success. It SHALL NOT ask the
user to pick paths and SHALL NOT process every path.

#### Scenario: Nothing piped
- **WHEN** `true | rcloud sync --path-id -` runs
- **THEN** no path is synced, no selection prompt appears, a notice is written to stderr and the exit code is 0
