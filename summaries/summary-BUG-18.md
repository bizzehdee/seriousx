# B18: Back to windowed, the window keeps nearly the size of the screen

## Spec

[spec-BUG-18](../specs/spec-BUG-18.md)

## Work carried out

1. **Fix.** `window_mode.rs`: `WindowedPlace` keeps the window's inner size and outer position when a switch leaves windowed, and only then, so the full-screen size of the fill-the-screen and exclusive steps is never kept. Back in windowed, `ModeSwitch::restore_windowed` asks `winit` for that size and position, or, for a window that started in full screen, for the window's default size, which `play.rs` now passes to `ModeSwitch::new`.
2. **Tests.** After windowed, fill the screen and exclusive, the place kept is the windowed one; a window that started full screen has none.

## Deviations from the spec

None.

## Verification

- On Windows: 605 tests passed; in WSL: 633 tests passed; none failed; `cargo fmt`, `cargo clippy` with warnings as errors, and the build pass on both (with B19).

## Not verified

- The window's size and position after the cycle, on Windows, X11 and Wayland: the owner's check. Wayland gives no window position, so only the size comes back there; a window that started full screen comes back at the default size, not centred.
- Candidate 2, a maximised state, is ruled out only if the owner's check shows the earlier size.

## Follow-up

None.
