# B17: The window is white at first on Windows

## Spec

[spec-BUG-17](../specs/spec-BUG-17.md)

## Work carried out

1. **Show on the first frame.** `crates/app/src/play.rs`: on Windows, `window_attributes` creates the window hidden. `ToWindow::Show` makes the window thread show it. `Screen::first_present` sends it once, after the first present of the video, of a screen of the UI or of the loading screen; the test pattern presents through the video's path. No test added, as the spec said.
2. **Documents.** The bug entry.

## Deviations from the spec

None.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass on Windows. `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` pass on Windows in a second target folder (`target/check`), as the owner's client held `target\debug\seriousx.exe` open: 572 tests passed, none failed.

## Not verified

- The owner's check that the window opens on the loading screen with no white.
- The Linux build: the change there is behind `cfg(windows)`, so Linux builds the same code as before, apart from the new event and the first-present flag, which are not platform-specific.

## Follow-up

None.
