# Proposal

## Why

`--output json` gives data commands a stable output, but nothing can consume it:
`sync`, `sync status` and `sync diff` only take ids from their own flags, so
`rcloud sync status | rcloud sync` does not work. This change makes the
commands that take paths able to take them from another command, with no new
flag.

## What Changes

- `--path-id -` reads path ids from stdin, separated by whitespace (one per
  line works). It is valid on `sync`, `sync status` and `sync diff`, may be
  mixed with literal `--path-id` values, and reads stdin once however many `-`
  are given. Ids read from stdin go through the same resolution as any other id
  (full id or unique prefix).
- If stdin gives no ids, the command does nothing and succeeds, with a notice on
  stderr. It never falls back to asking for paths.
- `sync` (batch) asks the direction of each path, so it needs a terminal. Without
  one it fails before syncing anything, and the error points to
  `sync path <ID> --direction`.
- `sync` (batch) exits with a non-zero code when any path failed, instead of
  succeeding after logging the failures.

Typical use, with `jq` as the glue:

```
rcloud sync status --output json | jq -r '.[] | select(.status != "unchanged") | .id' | rcloud sync --path-id -
```

## Capabilities

### New Capabilities
- `sync-batch`: what `rcloud sync` does when it syncs several paths: it needs a
  terminal to ask the direction, and it reports failures in its exit code.

### Modified Capabilities
- `id-resolution`: ids may also be read from stdin with `--path-id -`.

## Impact

- `src/cli/run.rs`: expands `-` once, at the same boundary that already resolves
  ids; handles the empty case before any handler runs.
- `src/cli/commands/sync/handlers/all.rs`: terminal check up front and a failed
  count that becomes the exit code.
- `README`/`docs/OUTPUT.md`: document `--path-id -` and the `jq` example.
- No new dependencies and no new flags. `sync status` and `sync diff` keep their
  output; prompts keep reading from the terminal while stdin is a pipe (checked
  with a pty).

## Assumptions

- Only the `-` convention for now. A subcommand that applies `sync status`
  records directly (`sync apply`) is left for later.
- Whether a terminal exists is decided by whether stderr is a terminal, since the
  prompts are drawn there.
- `sync path <PATH_ID>` and the `--id` options of `path` and `remote` do not read
  stdin.
