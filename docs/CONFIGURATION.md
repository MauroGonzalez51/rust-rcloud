# Configuration

rcloud keeps two files under your platform config directory by default (override
with `--config` / `--registry`):

- **`rcloud.toml`** — application settings: temp directory and TUI key
  bindings. Created from a built-in default on first run.
- **`registry.json`** — your remotes and path mappings. Reads are file-locked
  and writes are transactional (a failed write rolls back cleanly).

Example `rcloud.toml`:

```toml
[core]
# Directory for intermediate files created by hooks.
# Defaults to the system temp directory when unset.
# temp_path = "/tmp/rcloud"

[tui.keys]
quit  = ['q']
up    = ['k']
down  = ['j']
left  = ['h']   # go back / to parent
right = ['l']   # enter submenu / execute
```
