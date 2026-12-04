## Context

`run.rs` already resolves every id option once, at the command boundary
(`resolve_paths`), and hands full ids to the handlers. `select::resolve_paths`
asks for paths with a multi-select when both `--path-id` and `--tags` are empty,
which is the trap for an empty stdin. `sync_all` asks the direction once per path
through `sync_single`, asks "Continue with the remaining paths?" after a failure
and returns `Ok` whatever happened. Checked with a pty: when stdin is a pipe and
a terminal exists, `inquire` still draws its prompts and does not fail with "not
a TTY".

## Goals / Non-Goals

**Goals:**
- A path list produced by one command feeds `sync`, `sync status`, `sync diff`.
- No new flags; the `-` convention only.

**Non-Goals:**
- `sync apply` or any direction handed over by `sync status`.
- Reading stdin for `sync path`, `path` and `remote` id options.
- Running `sync` batch unattended: it asks the direction, so it needs a terminal.

## Decisions

**Expansion lives next to resolution.** `resolve_paths` in `run.rs` gains the
step before resolving: if any value is `-`, read stdin to the end once, split on
whitespace and replace the `-` by those tokens; every token then goes through
`Registry::resolve_path_id` like the rest. It returns whether stdin was used.
Alternative considered: a clap `value_parser`. Rejected: it has no registry, so
prefixes could not be resolved there, and reading stdin inside clap parsing hides
a side effect.

**Empty stdin short-circuits in `run.rs`, not in the handlers.** When stdin was
used and the expanded id list is empty (and no `--tags`), `run.rs` logs a warning
and returns before calling the handler. Otherwise the empty list would reach
`select::resolve_paths` and open the multi-select (or select everything with
tags), which is the opposite of what a pipe means. `--tags` given next to an empty
stdin still runs: tags are a selection of their own.

**Terminal check at the top of `sync_all`**, before the first path, using
`std::io::IsTerminal` on stderr (prompts are drawn there). Failing first keeps a
half-run batch from happening. stdin is not checked: it is the pipe by design.

**Exit code by counting.** `sync_all` counts failed paths and, after the loop,
returns `Err("N path(s) failed to sync")` when the count is above zero, so
`main` exits non-zero. The "Continue?" prompt stays as is. Declining it also
returns the error: the batch did not finish.

## Risks / Trade-offs

- **`sync 2>log` looks non-interactive** to the stderr check and would fail even
  at a keyboard → accepted; prompts are drawn on stderr, so without it they are
  invisible anyway.
- **Batch sync now fails on any failed path**, which changes the exit code for
  people who ran it interactively → intended; it was reporting success after
  failures.
- **Stdin tokens split on whitespace**, so an id can never contain a space → ids
  are UUIDs.
