# A package named `core` collides with Rust's built-in `core` crate

Established: 2026-12-10.

The plan's layout has a directory `crates/core`. A package that takes its name from that directory is named `core`, the same as the crate in Rust's standard library. Cargo accepts the name but warns against it.

Evidence, from `cargo new --lib core` with cargo 1.100.1:

```
warning: package name `core` may be confused with the package with that name in Rust's standard library
It is recommended to use a different name to avoid problems.
```

Decision: the directories keep the plan's short names, and every package is named `seriousx-<directory>` (`seriousx-core`, `seriousx-auth`). The library names in code are `seriousx_core`, `seriousx_auth`.
