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
