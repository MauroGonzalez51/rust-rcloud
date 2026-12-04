# Output

The contract shared by the commands that print data.

The commands that print data (`path list`, `remote list`, `remote ls`,
`sync status`, `sync diff`, `path metadata`) share one contract:

- Only data goes to stdout. Logs at every level (including `-v`, `-vv`, `-vvv`),
  warnings, errors and prompts go to stderr, so `rcloud ... | other-tool` only
  receives data.
- While a command waits on rclone with nothing else to show (`sync status`,
  `path metadata`, `remote ls`, remote feature detection), a spinner or counter
  is drawn on stderr. It is drawn only when stderr is a terminal and hidden with
  `-v`, so pipes, cron and CI never see it.
- Transfers (`sync path`, batch `sync`) show a bytes bar of their own (done out
  of total, speed, ETA) when rclone's progress can be read, which rcloud checks
  once per run with a tiny local copy. When it cannot, or when stderr is not a
  terminal, or with `-v`, rclone's own `--progress` display is used as before.
- A selection that needs a terminal (`sync status` or `sync diff` without
  `--path-id` or `--tags`, `path metadata` or `remote ls` without an id) fails
  without one, naming what to pass.
- `--output <text|json>` (global, default `text`). `json` prints one array of
  objects with fixed field names and nothing else; an empty result is `[]`.
- `text` prints one aligned line per record, always in the same order: the id,
  what the record is about, then its state and details. Ids are shown as their
  first 8 characters (like a short git hash). `json` carries the full id.
- Anything that takes an id (`--path-id`, `--id`, `--remote-id`,
  `sync path <PATH_ID>`, ...) accepts the full id or a unique prefix of at
  least 4 characters, so the id shown in `text` can be pasted back. An ambiguous
  prefix is an error listing the matches.
- `--path-id -` (on `sync`, `sync status` and `sync diff`) reads path ids from
  stdin, one per line or separated by any whitespace, so one command can feed
  the next. Empty stdin does nothing and succeeds, with a notice on stderr.
  Batch `sync` still asks the direction of each path, so it needs a terminal.
- No ANSI colors when stdout is not a terminal.

```bash
rcloud sync status --output json
# [{"id": "...", "local_path": "...", "remote_path": "...",
#   "status": "local_changed", "action": "push", "error": null}]
```

```bash
rcloud sync status --output json | jq -r '.[] | select(.status != "unchanged") | .id' | rcloud sync --path-id -
```

JSON fields: `path list` has `id`, `local_path`, `remote_path`, `remote_id`,
`hooks`, `tags`. `remote list` has `id`, `name`, `provider`, `metadata`
(`yes`, `no`, `unknown`). `sync status` has `id`, `local_path`, `remote_path`,
`status` (`unchanged`, `local_changed`, `remote_changed`, `diverged`,
`never_synced`, `local_missing`, `remote_unknown`, `error`), `action` (`push`,
`pull` or `null`) and `error`. `sync diff` has `id`, `local_path`, `baseline`,
`error` and `changes` (`{kind, file}`). `path metadata` has `id`,
`remote_path` and `metadata`. `remote ls` is an array of strings.
