# Spec Delta

## Purpose

Lets a Zip hook store a directory on the remote as a small fixed number of
archives ("pools") so that a push uploads only the archives whose content
changed, keeping the number of remote objects low.

## ADDED Requirements

### Requirement: Pool layout is selectable with a pool count
The Zip hook SHALL offer a `Pool` layout in addition to `Archive` and `Files`.
Choosing it SHALL require a pool count between 1 and 1024 inclusive, defaulting
to 16, and the layout and count SHALL apply to both push and pull of the path.
Paths configured before this layout existed SHALL keep working unchanged.

#### Scenario: Selecting Pool asks for a count
- **WHEN** the user adds or edits a Zip hook and selects the Pool layout
- **THEN** the user is asked for the pool count, 16 is offered by default, and a value outside 1 to 1024 is rejected

#### Scenario: Existing paths are unaffected
- **WHEN** a path configured with the `Archive` or `Files` layout is loaded after this change
- **THEN** it behaves exactly as before

### Requirement: Pool layout requires a directory
A path using the Pool layout SHALL have a directory as its local path.

#### Scenario: A single file is rejected
- **WHEN** a push runs with the Pool layout on a local path that is a file
- **THEN** the push fails with an error saying the layout needs a directory, and nothing is uploaded

### Requirement: Remote layout of a pool payload
A pushed pool payload SHALL appear on the remote as a directory named like the
path's remote name without a `.zip` extension. The directory SHALL contain one
archive per non-empty pool, named `pool-` followed by the pool number padded to
at least three digits and a `.zip` extension, and the state marker. Each
archive SHALL contain the pool's files with their relative paths.

#### Scenario: Directory contents after the first push
- **WHEN** a directory of 691 files is pushed with the Pool layout and a count of 16
- **THEN** the remote directory holds at most 16 pool archives and the state marker, and no other objects

#### Scenario: Pools without files are not created
- **WHEN** a directory of 3 files is pushed with a count of 16
- **THEN** at most 3 pool archives exist on the remote

### Requirement: Stable assignment of files to pools
Every file SHALL belong to exactly one pool, and the pool SHALL depend only on
the file's relative path and the pool count.

#### Scenario: A change touches one pool
- **WHEN** one file's content changes between two pushes with the same pool count
- **THEN** the contents of at most one pool archive differ between the two pushes

#### Scenario: Adding or removing a file touches one pool
- **WHEN** a file is added to, or removed from, the directory between two pushes with the same pool count
- **THEN** at most one pool archive is built and uploaded or removed

#### Scenario: Same result on another machine
- **WHEN** two machines push the same directory contents with the same pool count
- **THEN** they assign every file to the same pool

### Requirement: Incremental push
A push SHALL build and upload only the pools whose content changed since the
last push recorded on the remote, and SHALL NOT read or rebuild the others. The
remote SHALL record enough state for a later push to decide this without
downloading any pool.

#### Scenario: One changed file
- **WHEN** one file changes after a successful push and the path is pushed again
- **THEN** exactly one pool archive is uploaded, plus the state marker

#### Scenario: Nothing changed
- **WHEN** a path is pushed again with unchanged content and without `--force`
- **THEN** nothing is uploaded and the push reports that the content is unchanged

#### Scenario: A pool is missing on the remote
- **WHEN** a pool archive was deleted from the remote and the path is pushed again with unchanged local content and `--force`
- **THEN** the missing pool is rebuilt and uploaded

### Requirement: A failed push never overstates the remote
The state marker SHALL be uploaded only after every pool archive of that push
has uploaded successfully.

#### Scenario: Upload fails part-way
- **WHEN** the upload of a pool archive fails during a push
- **THEN** the marker on the remote still describes the previous push, and the next push uploads the pool that failed

### Requirement: Deterministic pool archives
Building the same pool from the same files SHALL produce byte-identical
archives, regardless of when, where or in which order the files are read.

#### Scenario: Rebuilt pool is not re-uploaded
- **WHEN** the remote marker is lost, the path is pushed again with unchanged content, and the pools are rebuilt
- **THEN** pool archives already on the remote are recognised as identical and are not uploaded again

### Requirement: Pull restores the whole tree
A pull of a pool payload SHALL download every pool archive and restore all the
files with their relative paths and contents as they were pushed. Files matched
by an exclude pattern at push time SHALL NOT be restored.

#### Scenario: Round trip
- **WHEN** a directory is pushed with the Pool layout, deleted locally, and pulled
- **THEN** the restored tree has the same files with the same contents as the pushed one, and the state marker is not restored as a file

#### Scenario: Remote has no pool archives
- **WHEN** a pull with the Pool layout finds a remote directory that holds entries but no pool archive, for example a path last pushed with another layout
- **THEN** the pull fails with an error naming the likely cause, and the local directory is left intact, including when `--clean` was given

### Requirement: Mirror deletion
After a push, the remote SHALL NOT keep a pool archive that rcloud uploaded for
the path and that no longer has any file. The push SHALL NOT delete any remote
object that rcloud did not upload for the path.

#### Scenario: Last file of a pool removed
- **WHEN** every file of one pool is removed locally and the path is pushed
- **THEN** that pool's archive is removed from the remote and the other pools are untouched

#### Scenario: Foreign objects are kept
- **WHEN** a user placed an unrelated file inside the remote directory and the path is pushed
- **THEN** that file is still there afterwards

### Requirement: Changing the pool count
When the pool count of a path changes, the next push SHALL upload every pool
archive for the new count and SHALL remove the archives of the old partition
that the new one does not use.

#### Scenario: Count reduced
- **WHEN** the count changes from 16 to 8 and the path is pushed
- **THEN** the remote ends with at most 8 pool archives, none of them left over from the old partition

### Requirement: Exclusions
Files matched by an exclude pattern SHALL NOT be part of any pool, and adding a
pattern SHALL remove the matching files from the pools on the next push.

#### Scenario: Pattern added later
- **WHEN** a pattern matching an already pushed file is added and the path is pushed with `--force`
- **THEN** the file is no longer in any pool on the remote, and only the pool that held it was rebuilt

### Requirement: Encryption composes without re-uploading unchanged pools
With an Encryption hook after the Pool layout, pool archives SHALL be stored
encrypted. A push SHALL NOT re-encrypt or re-upload a pool whose plaintext
content did not change.

#### Scenario: One changed file with encryption
- **WHEN** one file changes after a successful encrypted push and the path is pushed again
- **THEN** exactly one pool archive is encrypted and uploaded, plus the marker

#### Scenario: Encrypted round trip
- **WHEN** an encrypted pool payload is pulled with the correct password
- **THEN** the restored tree matches the pushed one
