# `Cargo.lock` gains more entries than `cargo tree` shows

Established: 2026-12-10, with `str0m` 0.26.0 (T32 and T36).

`cargo tree` lists the packages that are built for one target with the chosen features. `Cargo.lock` holds the resolution for every target and every optional dependency, so it also gains packages that are never built here.

Observed: before the owner approved `str0m`, a scratch project counted 34 new packages with `cargo tree`. Adding `str0m` to the workspace added 55 entries to `Cargo.lock`. 37 of them are built on Windows: the 34, and a second version of `getrandom`, `rand` and `rand_core`, which the scratch project did not need because it had no other dependency to conflict with. The other 18 belong to features and targets that the build does not use.

So, before telling the owner what a dependency adds:

- Add it in a copy of the real workspace, not in an empty project. Only then do version conflicts with the existing dependencies show.
- Give both figures: the entries added to `Cargo.lock`, and how many of them are built.

To count the built ones: compare the new `name version` pairs of `Cargo.lock` with the output of `cargo tree --workspace --locked --prefix none`.
