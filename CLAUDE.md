# Rules

- No ternaries. Rust has none, so the same rule applies to `if … else` used as a value inside another expression: use small functions, early returns, or a plain `if` statement.
- Never `dyn Any` or `transmute` to get around the type system. Prefer a typed conversion. Evaluate every `as` cast case by case: when it can lose data, use `From`/`TryFrom` instead.
- Top-level functions are always `fn` items, not closures bound to a `let`, `const` or `static`.
- cargo only, for everything it owns: `cargo add`, `cargo remove`, `cargo update`, `cargo set-version`. Never hand-edit dependencies in `Cargo.toml` or `Cargo.lock` when a cargo command can do it.
- After changing a file, run `cargo fmt -p <package>` then `cargo clippy -p <package> --all-targets --fix --allow-dirty`, with `<package>` the one that owns the file (`rcloud` or `rcloud-librclone`). For code behind a feature, add `--features <feature>` to the clippy command when the package is the root crate (`--features embedded` for `rcloud`), and `--features <crate>/<feature>` for any other crate (`--features rcloud-librclone/embedded` for `rcloud-librclone`).
- Caveman style for replies. Keep code and identifiers exact.
