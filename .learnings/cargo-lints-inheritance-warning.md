# Cargo warns when a workspace member has no `[lints]` table

Established: 2026-12-10.

The workspace sets `unsafe_code = "forbid"` in `[workspace.lints.rust]`. The three backend crates must not inherit it, because unsafe code is allowed there. Leaving the `[lints]` table out of a member's manifest makes cargo 1.100.1 print a warning on every build:

```
warning: missing `[lints]` to inherit `[workspace.lints]`
  --> crates\decoder-gpu-video\Cargo.toml
   = note: `cargo::missing_lints_inheritance` is set to `warn` by default
help: to clarify your intent to not inherit, add:
 9 + [lints]
```

An empty `[lints]` table in the member's manifest states the intent and removes the warning. Each backend crate has one, with a comment. A new backend crate needs the same empty table. Every other new crate needs `[lints] workspace = true`.

`cargo clippy -- -D warnings` does not fail on this warning, because it comes from the manifest and not from the compiler.
