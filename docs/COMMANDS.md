# Commands

Every command works both non-interactively (with flags) and interactively (prompting for anything omitted). The commands that print data follow [OUTPUT.md](OUTPUT.md).

## Remotes

```bash
rcloud remote list                        # list configured remotes
rcloud remote add [--name <N>] [--provider <P>]   # picks from `rclone listremotes`
rcloud remote update --id <ID> [--name <N>] [--provider <P>]   # re-detects provider and features
rcloud remote remove --id <ID>
rcloud remote ls <REMOTE_PATH>            # e.g. mydrive:documents
rcloud remote ls --path-config <PATH_ID> # resolve the path from the registry
```

## Paths

```bash
rcloud path list
rcloud path add --remote-id <ID> --local-path <PATH> --remote-path <PATH>
rcloud path edit [--id <ID>]   # change local path, remote path and hooks (prefilled)
rcloud path remove --id <ID>
rcloud path metadata [--id <ID>] [--all]  # show the metadata stored on the remote copy
```

## Sync

```bash
rcloud sync status [--path-id <ID>]... [--tags tag1,tag2]
rcloud sync diff [--path-id <ID>]... [--tags tag1,tag2]
rcloud sync path <PATH_ID> --direction <push|pull> [-F|--force] [-C|--clean] [--metadata KEY=VALUE]...
rcloud sync [--path-id <ID>]... [--tags tag1,tag2] [-F] [-C]
```

- `--force` / `-F`: sync even if the content hash is unchanged. A forced push
  rewrites an identical remote copy, so changed metadata lands on it.
- `--clean` / `-C`: remove the local destination before a pull.
- `--metadata KEY=VALUE` (repeatable): extra metadata to attach on push. Without
  it, an interactive push asks for metadata keys (Enter skips). Keys starting
  with `rcloud-` are reserved.
  If the remote object already has user metadata, push lists it in a
  multi-select (all preselected) and asks each kept value, prefilled. A
  `--metadata` value that differs from the remote one wins as the default, and
  the prompt shows the value it overwrites. Unselected keys are blanked.
- `sync` (no subcommand) syncs several paths: repeat `--path-id`, add `--tags`,
  or give neither to pick them from a multi-select.
- `sync status [--path-id <ID>]... [--tags ..]` compares the local hash, the hash of the last sync and the remote
  hash per path and prints what each needs (push, pull, diverged, ...). It
  transfers nothing. Same selection as `sync`: ids, tags, or a multi-select.
- `sync` asks for the direction of each path, one by one, so it needs a
  terminal: without one it fails before syncing anything. To sync unattended use
  `sync path <ID> --direction`. It exits non-zero when any path failed.
- `--path-id -` (on `sync`, `sync status` and `sync diff`) reads the ids from
  stdin, separated by whitespace, and can be mixed with literal `--path-id`
  values. Empty stdin is a no-op that succeeds with a notice on stderr:
  `rcloud sync status --output json | jq -r '.[] | select(.status != "unchanged") | .id' | rcloud sync --path-id -`

### Remote metadata

On push, rcloud stores the content hash on the remote object (`rcloud-hash`)
as custom metadata. On pull it reads that hash first and skips the download
when it matches the local content. This needs a backend that stores custom
metadata (Google Drive does); rcloud detects that from
`rclone backend features` when you add a remote, and falls back to the plain
flow on backends that do not.

User metadata is stored as `rcloud-user-<KEY>`, so it stays apart from rcloud's
own keys and from what the backend adds (`mtime`, `owner`, ...). Some backends
(Drive) merge metadata on overwrite and cannot delete a key, so a dropped key is
written with an empty value, which reads as absent.

## Other

```bash
rcloud registry edit             # open the registry in $VISUAL / $EDITOR
rcloud configure                 # check rclone and initialize the registry
rcloud completion <shell>        # generate shell completions (bash, zsh, ...)
```

## Global options

Available on every subcommand:

| Flag                | Description                                         |
| ------------------- | --------------------------------------------------- |
| `-v`                | Verbosity: `-v` info, `-vv` debug, `-vvv` trace     |
| `-c`, `--config`    | Path to the config file (`.toml`)                   |
| `-r`, `--registry`  | Path to the registry file (`.json`)                 |
| `--rclone`          | Path to the `rclone` binary (`RCLONE_PATH` env var) |
