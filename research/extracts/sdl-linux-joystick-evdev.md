# SDL's Linux joystick driver: numbering, starting state and dropped events

Source: `src/joystick/linux/SDL_sysjoystick.c` of `libsdl-org/SDL` at commit `d9b6d25f`, retrieved 2026-12-11 from <https://raw.githubusercontent.com/libsdl-org/SDL/d9b6d25f/src/joystick/linux/SDL_sysjoystick.c>. Licence: zlib, in `sources/t122-controllers-2026-12-11/sdl-LICENSE.txt`. The code file is not kept here, as the index says; line numbers are of that commit.

SDL's controller database names a device's controls by this numbering (`b<n>`, `a<n>`, `h<n>.<mask>`), so a reader that uses the database must number them the same way.

## Numbering (lines 1220 to 1300)

- **Buttons:** first each key code the device has from `BTN_JOYSTICK` (0x120) up to, not including, `KEY_MAX` (0x2ff); then each from 0 up to, not including, `BTN_JOYSTICK`. The second run includes keyboard codes such as `KEY_BACK` and `KEY_RECORD`, not only `BTN_MISC` and above.
- **Hats:** for each pair `ABS_HAT0X`/`ABS_HAT0Y` to `ABS_HAT3X`/`ABS_HAT3Y` that the device has either of, a hat when `GuessIfAxesAreDigitalHat` says its axes are digital (lines 1176 to 1205): both ranges -1 to 1, or neither axis with `fuzz`, `flat` or `resolution`. Hats are numbered in the order found.
- **Axes:** each axis code from 0 up to, not including, `ABS_MAX` (0x3f) that the device has, skipping only the axes of a digital hat. A hat pair that is not digital is numbered as two axes.

## Starting state and dropped events (lines 1790 to 1840, 1920 to 1995)

- `PollAllValues` reads every axis and hat with `EVIOCGABS` and every button with `EVIOCGKEY`.
- On `SYN_DROPPED` SDL sets `recovering_from_dropped` and ignores every event until the next `SYN_REPORT`; at that report it calls `PollAllValues`, so that the state matches the device again.
