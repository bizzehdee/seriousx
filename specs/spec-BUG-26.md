# BUG-26: The native Linux reader numbers buttons and hats differently from SDL

## Source

[B26](../tasks/bugs.md); SDL's numbering, [extract](../research/extracts/sdl-linux-joystick-evdev.md).

## Behaviour

`Layout::of` numbers as SDL at `d9b6d25f`:

- buttons: each key code from `BTN_JOYSTICK` to below `KEY_MAX`, then from 0 to below `BTN_JOYSTICK`;
- hats: each pair of `ABS_HAT0X` to `ABS_HAT3Y` that the device has either axis of, when its axes look digital (both ranges -1 to 1, or neither with `fuzz`, `flat` or `resolution`), numbered in order;
- axes: each code below `ABS_MAX` that the device has and whose range reads, skipping only a digital hat's axes.

It takes each axis's range information, which `Device::open` already reads.

## Tests

- The `xpad` layout numbers as before.
- A key code below `BTN_MISC` (`KEY_RECORD`) is numbered after the joystick buttons; `KEY_MAX` is not numbered.
- A hat pair with an analog range and `fuzz` is numbered as two axes, not a hat.

## Done when

The checks pass. Not checked on a controller that reports a key code; the owner's pad reports none.
