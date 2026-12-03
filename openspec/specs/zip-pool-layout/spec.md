# zip-pool-layout Specification

## Purpose
Lets a Zip hook store a directory on the remote as a small number of archives
("shards", grouped in a "pool") so that a push uploads only the archives whose
content changed, keeping the number of remote objects low. Also makes a remote
directory declare what it holds and belong to a single path.

## Requirements

### Requirement: Pool layout is selectable with a shard setting
The Zip hook SHALL offer a `Pool` layout in addition to `Archive` and `Files`.
Choosing it SHALL require a shard setting that is either a count between 1 and
1024 inclusive or `Auto`, and the layout and setting SHALL apply to the push of
the path. The prompt SHALL show a recommended count computed from the size of
the source. Paths configured before this layout existed SHALL keep working
unchanged.

#### Scenario: Selecting Pool asks for the shard setting
- **WHEN** the user adds or edits a Zip hook and selects the Pool layout
- **THEN** the user is asked for the shard setting, the recommended count is shown, `Auto` is offered, and a count outside 1 to 1024 is rejected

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
archive per non-empty shard, named `shard-` followed by the shard number padded
to at least three digits and a `.zip` extension, and the state marker. Each
archive SHALL contain the shard's files with their relative paths.

#### Scenario: Directory contents after the first push
- **WHEN** a directory of 691 files is pushed with the Pool layout and 16 shards
- **THEN** the remote directory holds at most 16 shard archives and the state marker, and no other objects

#### Scenario: Shards without files are not created
- **WHEN** a directory of 3 files is pushed with 16 shards
- **THEN** at most 3 shard archives exist on the remote

### Requirement: Stable assignment of files to shards
Every file SHALL belong to exactly one shard, and the shard SHALL depend only on
the file's relative path and the shard count.

#### Scenario: A change touches one shard
- **WHEN** one file's content changes between two pushes with the same shard count
- **THEN** the contents of at most one shard archive differ between the two pushes

#### Scenario: Adding or removing a file touches one shard
- **WHEN** a file is added to, or removed from, the directory between two pushes with the same shard count
- **THEN** at most one shard archive is built and uploaded or removed

#### Scenario: Same result on another machine
- **WHEN** two machines push the same directory contents with the same shard count
- **THEN** they assign every file to the same shard

### Requirement: Automatic shard count
With the `Auto` setting, a push SHALL choose the shard count locally, without
reading the remote beyond the state marker. With no history it SHALL use the
recommended count. With history it SHALL keep the count recorded on the remote
unless a different count would upload so much less on typical pushes that the
full re-upload of changing it repays itself within five pushes. A fixed count
SHALL never be changed by rcloud.

#### Scenario: First push with Auto
- **WHEN** a directory is pushed for the first time with `Auto`
- **THEN** the recommended count for its size is used and recorded on the remote

#### Scenario: A single push does not re-partition
- **WHEN** one file changes after a push made with `Auto` and the saving of any other count, over five pushes, is smaller than the cost of re-uploading everything
- **THEN** the count is kept and only the shard holding the changed file is uploaded

#### Scenario: A better count repays itself
- **WHEN** the changes between pushes are small and a different count would save enough per push to repay a full re-upload within five pushes
- **THEN** the push uses that count, uploads every shard, removes the old partition, and logs the old and new count and the estimated saving

#### Scenario: A fixed count is respected
- **WHEN** the setting is a count and the data grows past what `Auto` would pick
- **THEN** the count does not change

### Requirement: Incremental push
A push SHALL build and upload only the shards whose content changed since the
last push recorded on the remote, and SHALL NOT read or rebuild the others. The
remote SHALL record enough state for a later push to decide this without
downloading any shard.

#### Scenario: One changed file
- **WHEN** one file changes after a successful push and the path is pushed again
- **THEN** exactly one shard archive is uploaded, plus the state marker

#### Scenario: Nothing changed
- **WHEN** a path is pushed again with unchanged content and without `--force`
- **THEN** nothing is uploaded and the push reports that the content is unchanged

#### Scenario: A shard is missing on the remote
- **WHEN** a shard archive was deleted from the remote and the path is pushed again with unchanged local content and `--force`
- **THEN** the missing shard is rebuilt and uploaded

### Requirement: A failed push never overstates the remote
The state marker SHALL be uploaded only after every shard archive of that push
has uploaded successfully and the shards that no longer have files have been
removed.

#### Scenario: Upload fails part-way
- **WHEN** the upload of a shard archive fails during a push
- **THEN** the marker on the remote still describes the previous push, and the next push uploads the shard that failed

#### Scenario: Marker upload fails after removals
- **WHEN** the marker upload fails after obsolete shards were removed
- **THEN** the next push completes without error and leaves the remote consistent with the new marker

### Requirement: Deterministic shard archives
Building the same shard from the same files SHALL produce byte-identical
archives, regardless of when, where or in which order the files are read. This
applies without Encryption; an encrypted shard differs on every build.

#### Scenario: Rebuilt shard is not re-uploaded
- **WHEN** the remote marker is lost, the path is pushed again with unchanged content and no Encryption, and the shards are rebuilt
- **THEN** shard archives already on the remote are recognised as identical and are not uploaded again

### Requirement: Pull restores the whole tree
A pull of a pool payload SHALL download every shard archive and restore all the
files with their relative paths and contents as they were pushed. Files matched
by an exclude pattern at push time SHALL NOT be restored.

#### Scenario: Round trip
- **WHEN** a directory is pushed with the Pool layout, deleted locally, and pulled
- **THEN** the restored tree has the same files with the same contents as the pushed one, and the state marker is not restored as a file

#### Scenario: Remote has no shard archives and no marker
- **WHEN** a pull with the Pool layout finds a remote directory that holds entries but no shard archive and no marker
- **THEN** the pull fails with an error naming the likely cause, and the local directory is left intact, including when `--clean` was given

### Requirement: The remote declares its layout
The state marker of a Zip directory payload SHALL record the layout that wrote
it as `rcloud-payload`, with the value `zip-files` or `zip-pool`. A marker
without that key declares nothing and SHALL NOT be compared. Before moving any
data, pull and push SHALL compare a declared layout with the configured layout. A pull SHALL fail on a
mismatch, naming both values. A push SHALL fail on a mismatch unless `--force`
is given, and with `--force` it SHALL go on without deleting objects it did not
record.

#### Scenario: Pull with another layout
- **WHEN** a path configured as `Pool` is pulled from a directory whose marker says `zip-files`
- **THEN** the pull fails before downloading anything, the error names `zip-files` and `zip-pool`, and the local directory is left intact

#### Scenario: Push over another layout
- **WHEN** a path configured as `Pool` is pushed to a directory whose marker says `zip-files`
- **THEN** the push fails before uploading anything and says to purge the directory or use `--force`

#### Scenario: Push over another layout with force
- **WHEN** the same push runs with `--force`
- **THEN** the pool payload is uploaded, the marker is rewritten with `zip-pool`, and the old `.zst` objects are still there

#### Scenario: Marker without the key
- **WHEN** a path is pushed or pulled against a marker written before this change, with no `rcloud-payload`
- **THEN** nothing is compared and it works as before, and the next push adds the key

### Requirement: Mirror deletion
After a push, the remote SHALL NOT keep a shard archive that rcloud uploaded for
the path and that no longer has any file. The push SHALL NOT delete any remote
object that rcloud did not upload for the path.

#### Scenario: Last file of a shard removed
- **WHEN** every file of one shard is removed locally and the path is pushed
- **THEN** that shard's archive is removed from the remote and the other shards are untouched

#### Scenario: Foreign objects are kept
- **WHEN** a user placed an unrelated file inside the remote directory and the path is pushed
- **THEN** that file is still there afterwards

### Requirement: Changing the shard count
When the shard count of a path changes, whether by the user or by `Auto`, the
next push SHALL upload every shard archive for the new count and SHALL remove
the archives of the old partition that the new one does not use.

#### Scenario: Count reduced
- **WHEN** the count changes from 16 to 8 and the path is pushed
- **THEN** the remote ends with at most 8 shard archives, none of them left over from the old partition

### Requirement: Exclusions
Files matched by an exclude pattern SHALL NOT be part of any shard, and adding a
pattern SHALL remove the matching files from the shards on the next push.

#### Scenario: Pattern added later
- **WHEN** a pattern matching an already pushed file is added and the path is pushed with `--force`
- **THEN** the file is no longer in any shard on the remote, and only the shard that held it was rebuilt

### Requirement: Encryption composes without re-uploading unchanged shards
With an Encryption hook after the Pool layout, shard archives SHALL be stored
encrypted. A push SHALL NOT re-encrypt or re-upload a shard whose plaintext
content did not change.

#### Scenario: One changed file with encryption
- **WHEN** one file changes after a successful encrypted push and the path is pushed again
- **THEN** exactly one shard archive is encrypted and uploaded, plus the marker

#### Scenario: Encrypted round trip
- **WHEN** an encrypted pool payload is pulled with the correct password
- **THEN** the restored tree matches the pushed one

### Requirement: A remote directory belongs to one path
Adding a path, or editing a path so that its remote location changes, SHALL be
rejected when the resulting remote location, on the same remote, equals the
remote location of another path, contains it, or is contained in it. Editing a
path without changing its remote location SHALL NOT be blocked by such an
overlap. A registry that already holds such paths SHALL still load, and a push
of any of them SHALL warn, naming the other path.

#### Scenario: Same directory is rejected
- **WHEN** the user adds a path whose remote location equals another path's
- **THEN** it is rejected with an error naming the other path, and the registry is unchanged

#### Scenario: Nested directory is rejected
- **WHEN** the user adds a path whose remote location is inside, or contains, another path's
- **THEN** it is rejected with an error naming the other path

#### Scenario: Old registry still loads
- **WHEN** a registry saved before this change holds two paths that share a directory
- **THEN** it loads, pushing either path warns that the directory is shared, and editing one of them without changing its remote path is allowed
