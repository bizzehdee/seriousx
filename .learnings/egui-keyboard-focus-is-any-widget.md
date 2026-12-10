# egui "wants keyboard input" is true for any focused widget, not only a text field

Established: 2026-12-10, from the source of `egui` 0.38.0 and `egui-winit` 0.38.0 (T117).

- `egui_winit::State::on_window_event` sets `consumed` for a `KeyboardInput` event from `Context::egui_wants_keyboard_input`, which is `memory.focused().is_some()`: true for any focused widget.
- A click does not focus a button: in `egui` 0.38 only a `TextEdit` requests focus. But Tab moves focus to the next widget that is interested in it, a button included, and egui keeps that focus until a click elsewhere.
- So in the stream view, holding back every key press that egui "consumed" would let a Tab press over the bar swallow the game's keys. The window thread holds a key press back only when `Context::text_edit_focused()` is true, and lets every release through so that no key stays down on the console.
- The keyboard of `keyboard_mouse_window` sends keys while the window has focus, whether the pointer is held or not, so any text field over the video needs this check.
