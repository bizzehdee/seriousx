# BUG-24: The native Linux reader does not read buttons and the d-pad when a controller connects

## Source

[B24](../tasks/bugs.md); SDL's `PollAllValues`, [extract](../research/extracts/sdl-linux-joystick-evdev.md).

## Behaviour

- When a controller opens, the reader reads its buttons with `EVIOCGKEY` and its hats' axes with `EVIOCGABS`, as well as its other axes, so that the first reading is the controller's state.
- The reading of the whole state is one function, which B23 uses again after dropped events.

## Tests

- The state from a key bitmap and axis values: held buttons pressed, a hat's direction set, an axis normalised.
- The `EVIOCGKEY` request number against `linux/input.h`.

## Done when

The checks pass. The owner's run of T149 covers it on a controller: hold a button while the pad connects.
