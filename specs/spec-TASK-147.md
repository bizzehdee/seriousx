# T147: SDL's controller database as data

## Source

- [Phase 11](../tasks/task_phase_11.md); the database's format as SDL and `gilrs` read it; SDL's `SDL_CreateJoystickGUID` (`src/joystick/SDL_joystick.c` of `libsdl-org/SDL` at commit `d9b6d25f`).

## Behaviour

- `crates/controllers-native/data/gamecontrollerdb.txt` from `mdqinc/SDL_GameControllerDB` at commit `7593c5fe`, with its zlib-style licence beside it and an entry in `NOTICE`; built into the binary.
- An own parser: each line's GUID, name, platform, and the source of each control: a button (`b3`), an axis, whole or half and possibly inverted (`a2`, `+a2`, `-a2~`), or a hat's direction (`h0.4`).
- A lookup by the GUID that SDL builds from the bus, vendor, product and version, for the running platform: first all four, then vendor and product with any version, then any bus.
- The mapping turns a device's raw buttons, axes and hats into the `Reading` of T146.

## Tests

- Lines of each kind of source parse; malformed lines are skipped; the lookup order; a sample controller's raw input becomes the right `Reading`; the bundled file parses with every line counted.

## Done when

- The tests pass on Windows and WSL.
