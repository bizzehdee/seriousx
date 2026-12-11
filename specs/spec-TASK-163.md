# TASK-163: Settings in a session

## Source

[T163](../tasks/task_phase_10.md), the owner's change request of 2026-12-11: "settings should be available while inside a session". The owner's choices on the same day: a Settings button on the stream bar opens it, and a setting that cannot change during a stream is saved and applies to the next session.

## Behaviour

- The stream bar of a session started from the UI gains a **Settings** button, after "End session" and "Record". It opens the same Settings window as the console picker's, over the stream, with the stored settings and the window's current mode. The stream goes on behind it.
- While the window is open, the keyboard and the mouse belong to it: a click does not hold the pointer for the console, and no key goes to the console. The bar stays shown. The controller still goes to the console.
- **Save** stores every setting, as from the picker, and then:
  - takes effect at once: the window mode, the client's keys, keyboard and mouse on or off, the recordings folder, the scaling filter, and Audio Catch Up;
  - applies to the next session: the input device's controller choice, the input system, the decoder, the renderer, the presentation mode, the highest resolution, the controllers' button maps, and how the picker starts a session. Each of these shows "Applies to the next session" beside it in a session, from the moment it differs from what the stream runs with.
- **Cancel** closes the window and changes nothing.
- A refused save (the file cannot be written) shows its reason in the window, as from the picker.
- The window's other parts work as from the picker: the folder chooser, setting a client key (the key goes to the window, not the console), and setting a controller's buttons (the controller's presses go to the window, not the console, while a button is being set).

## Not in scope

- A session started by `seriousx play`: it has no stream bar.

## Tests

- The bar: the Settings button gives its action; the bar stays shown while the window is open.
- Which settings apply at once and which wait, as a table of the settings' fields, so that a new setting must be placed in one list.
- The window's marking of a setting that waits, against the settings the stream runs with.
- The window does not hold the pointer and sends no key to the console while it is open.
- Saving in a session applies the live settings (the renderer's filter, the sound's catch-up, the bar's folder).

## Done when

- The checks pass on Windows and Linux.
- The owner opens Settings in a session, changes a live setting and a next-session one, and sees the first take effect and the second marked.
