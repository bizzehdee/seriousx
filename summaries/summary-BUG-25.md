# BUG-25: The controller database's lookup takes a mapping of another bus

## Spec

[spec-BUG-25](../specs/spec-BUG-25.md)

## Work carried out

- `crates/controllers-native/src/database.rs`: `Database::find` takes the exact GUID, then the same vendor and product on the same bus, the lowest version first, and no longer another bus. A new `Database::find_on_any_bus` adds the any-bus fallback for a system that does not tell the bus.
- `crates/controllers-native/src/windows.rs`: the Windows backend calls `find_on_any_bus`, as Windows.Gaming.Input gives no bus and the backend names USB as a guess.
- Test: the lookup finds another version on the same bus, not the same device on another bus, and finds it there through `find_on_any_bus`.

## Deviations from the spec

- The spec had Windows lose the any-bus fallback too. Windows keeps it: the Windows backend does not know a controller's bus, so its GUID's bus is a guess, and on Windows the numbering comes from the HID descriptor, not from a driver that differs by bus.
- The Windows change is checked by reading only: no Windows target is installed here, as for B11.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass on Linux.
- `cargo test --workspace --locked`: 700 passed, 0 failed, 8 ignored.
- Windows, 2026-12-11, after B23 to B27: `cargo fmt`, `cargo clippy` with `-D warnings`, the build and `cargo test --workspace --locked` pass (670 passed, 0 failed). The owner ran the client with `--input-system native` on the Windows target machine, and the controller still works.
