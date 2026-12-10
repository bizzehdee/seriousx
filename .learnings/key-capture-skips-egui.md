# Setting a key binding must keep its keys from egui

Established: 2026-12-10, while building T112's settings screen.

- The window thread gives every window event to `egui_winit` before the client's own handling. A key pressed to set a binding would also reach egui, where Space or Enter clicks the focused button, which is the binding's own button, so the setting would start again.
- So while `WindowState.capturing` is set, `PlayWindow::capture_key` takes key events before `egui_winit` sees them, and before the client's actions and the console. Losing focus cancels the setting and still goes on to the window.
- The end of a setting goes to the draw thread through `WindowState.captured`, followed by an egui input that wakes it. The draw thread takes the end before it says whether a setting is still running; the other order would start the setting again.
- Outside a setting, a binding on a key that egui uses (Enter, Space, Tab) both acts and reaches egui on the picker and the settings screen.
