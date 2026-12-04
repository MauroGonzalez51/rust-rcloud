# id-resolution Specification

## Purpose
Lets any option or argument that takes a path or remote id accept a unique prefix of it, so the short id shown in text output can be pasted back. Resolution happens once at the command boundary and ambiguous prefixes fail instead of guessing.

## Requirements

### Requirement: Ids accept a unique prefix
Every command-line option or argument that takes a path id or a remote id SHALL
accept either the full id or a prefix of it of at least 4 characters. An exact
match SHALL win over any prefix. A prefix that matches exactly one id SHALL
resolve to that id.

#### Scenario: Exact id
- **WHEN** a command receives a full path id
- **THEN** it uses that path

#### Scenario: Unique prefix
- **WHEN** a command receives `42e3839a` and one path id starts with it
- **THEN** it uses that path

### Requirement: Ambiguous or unknown prefixes fail
A prefix matching more than one id SHALL fail with an error naming the prefix
and listing the matching ids, and SHALL NOT pick one. A prefix matching no id
SHALL fail with a not-found error. A value shorter than 4 characters that is not
an exact id SHALL fail as too short.

#### Scenario: Ambiguous prefix
- **WHEN** a command receives `ab12` and two path ids start with `ab12`
- **THEN** it fails with an error that names `ab12` and lists both ids, and nothing is synced

#### Scenario: Unknown prefix
- **WHEN** a command receives a prefix that no id starts with
- **THEN** it fails with a not-found error

#### Scenario: Too short
- **WHEN** a command receives `ab`
- **THEN** it fails saying a prefix needs at least 4 characters

### Requirement: Resolution happens once, at the command boundary
The engine SHALL keep working with full ids only. A short id or prefix SHALL be
resolved to a full id before any command logic uses it.

#### Scenario: Repeated option
- **WHEN** `--path-id` is given several times with a mix of full ids and prefixes
- **THEN** each value is resolved independently and the command receives only full ids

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
