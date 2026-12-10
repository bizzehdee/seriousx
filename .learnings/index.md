# Learnings

Results of verified assumptions (A1 to A10) and hardware checks are in [`docs/decisions/`](../docs/decisions/), not here.

| File | Covers | Read when |
|---|---|---|
| [cargo-package-named-core.md](cargo-package-named-core.md) | Why every package is named `seriousx-<directory>` and not after its directory. | Adding or renaming a crate. |
| [cargo-lints-inheritance-warning.md](cargo-lints-inheritance-warning.md) | Cargo warns about a workspace member that has no `[lints]` table. | Adding a crate, or changing `[workspace.lints]`. |
