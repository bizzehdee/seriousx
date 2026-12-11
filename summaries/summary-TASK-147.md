# T147: SDL's controller database as data

## Spec

[spec-TASK-147](../specs/spec-TASK-147.md)

## Work carried out

1. **Data.** `crates/controllers-native/data/gamecontrollerdb.txt` from `mdqinc/SDL_GameControllerDB` at commit `7593c5fe` (874 Windows and 754 Linux lines), with its zlib licence beside it and an entry in `NOTICE`; built into the binary.
2. **Parser.** `database.rs`: the GUID's bus, vendor, product and version, as SDL's `SDL_CreateJoystickGUID` lays them out; each control's source (button, whole or half axis, inverted, hat direction) and target (buttons, stick halves, triggers); a lookup by exact GUID, then the vendor and product with any version, then on any bus.
3. **Mapping.** `Mapping::read` turns a raw device's buttons, axes and hats into a `Reading`, with up-positive sticks and triggers from 0 to 1.

## Deviations from the spec

- None.

## Verification

- Tests: the GUID's fields, and GUIDs without a vendor refused; a line's buttons, hats, whole and half axes and inverted axis; lines of another platform, malformed lines and duplicates; the lookup's order; a button mapped to a trigger; the bundled file's line counts for each system.
- Windows checks passed (670 tests); WSL checks passed (695 tests).

## Not verified

- A controller that is not an Xbox controller, mapped through the database, on either target machine.

## Follow-up

None.
