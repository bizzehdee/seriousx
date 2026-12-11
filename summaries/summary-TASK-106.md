# T106: Review of the added crates

## Spec

[spec-TASK-106](../specs/spec-TASK-106.md)

## Work carried out

1. **Unused.** Each member's direct third-party crates were searched for in its sources and tests. All 27 crates are used, so none was removed and `Cargo.lock` is unchanged.
2. **Replaceable.** From `cargo metadata --locked`, the packages that leave the lock file when one crate alone goes, and the workspace's use of each crate. The record [t106-crate-review](../docs/decisions/t106-crate-review.md) lists every direct crate with its verdict.
3. **Decision.** The owner chose to replace `toml`, `tracing-subscriber` and `clap` with own code, as new tasks T125 to T127, and to keep `wiremock`.

## Deviations from the spec

- `clap` was listed at about 350 lines, over the spec's guide of about 300, because it was the only borderline case and the decision is the owner's. `wiremock` was listed although it is in tests only, and the record says so.
- `egui-winit`'s `links` feature (the `webbrowser` package) was measured as a feature, outside the spec's crate-level scope, because it is the one feature that keeps a package on its own. It is not listed: opening a URL that the service sends is a security boundary.
- Advisories were not checked; the record says so.

## Verification

- No code or manifest changed, so the checks of the last commit stand: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` with 592 passed, 0 failed, 4 ignored, run at the T96 change before this task.
- The package counts come from the resolved graph of the committed lock file; the own-code sizes are estimates, labelled so in the record.
