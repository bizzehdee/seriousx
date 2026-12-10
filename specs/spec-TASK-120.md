# T120: Controller button remapping

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): each button of the controller can be set to send another of the console's buttons, stored in the configuration file, with a way back to the default mapping.
- Bug [B8](../tasks/bugs.md#b8-left-trigger-with-x-does-nothing-in-a-game): the owner chose to fix the swapped X and Y of the "Generic X-Box pad" with this remapping.
- The owner's choices, 2026-12-10: the remapping is shown on an outline of an Xbox One controller, whose buttons are clicked to change the mapping; the 15 digital buttons can be remapped, and the triggers and sticks cannot; the clicked button is the console's, and the controller button pressed next is set to send it; a controller button sends one of the console's buttons or nothing, and two may send the same; the mapping is kept per controller name.
- Features served: [Gamepad input and rumble](../docs/features.md#gamepad-input-and-rumble), [Settings window](../docs/features.md#settings-window).

## Behaviour

- **Buttons.** The 15: A, B, X, Y, the left and right bumpers, View, Menu, Guide, the left and right stick clicks, and the four directions of the D-pad. A controller button is named by the console button it sends by default, as `gilrs` maps it: the button that `gilrs` calls `North` is "Y" even on a pad that marks it X (B8).
- **Mapping.** Each controller button sends one console button, or nothing. By default each sends its own. Two may send the same, and the console sees it pressed while either is. View and Menu together still stand for Guide, after the mapping.
- **Per controller.** A mapping belongs to a controller name, as the system reports it, and applies to the controller followed with that name, whether the input device names it or is the first controller. A controller with no mapping has the default.
- **Settings screen.** "Controller buttons" opens the remapping, in the settings screen, with:
  - the controller whose mapping is shown: the connected controllers and those with a stored mapping, starting with the input device's controller when it names one, else the first connected;
  - an outline of an Xbox One controller, drawn with lines (no picture and no logo): its body, the four face buttons, the bumpers, the triggers, View, Menu, Guide, the two sticks and the D-pad, each button with its console name. Under a button, the controller buttons that send it when that is not only its own; a button that no controller button sends is drawn faint. The triggers and sticks' movement are drawn and not clickable; a stick's click is its circle;
  - a "Nothing" box beside the outline;
  - a line: "Click a button, then press the controller button that should send it.";
  - "Default", which gives this controller the default mapping, and "Back".
- **Setting a button.** Clicking a console button, or "Nothing", highlights it and shows "Press the controller button that should send <name>." (or "…that should send nothing.") with "Cancel". The next button pressed on that controller is set; another click or "Cancel" stops waiting. While the controller is not connected, the line says "Connect <controller> to set its buttons." and waiting goes on. The triggers and sticks do not end the wait.
- **Save.** The mappings are saved with the other settings and apply from the next session.
- **File.** A table per controller in `seriousx.toml`: `[buttons."<controller name>"]`, with a key for each controller button that does not send its own, named `a`, `b`, `x`, `y`, `left_shoulder`, `right_shoulder`, `view`, `menu`, `guide`, `left_thumb`, `right_thumb`, `dpad_up`, `dpad_down`, `dpad_left`, `dpad_right`, and a value of one of those names or `"none"`. A controller at the default has no table. A name over 256 bytes or empty, an unknown key or value make the file invalid. For B8: `[buttons."Generic X-Box pad"]` with `x = "y"` and `y = "x"`.

## Units of work

1. **Mapping.** `seriousx-input`: the controller buttons and their names; `ButtonMap`, the console button or none for each, with the default; `state_of` applies it; `Gamepads::new` takes the mappings by controller name and uses the followed controller's; `Gamepads::next_press` gives the next controller button pressed, for the settings. Tests: the names both ways; a swap, two to one, none and the default; Guide from View and Menu after the mapping; the press of a `gilrs` button as its controller button.
2. **File.** `config.rs`: the `[buttons]` tables; `config_edit.rs`: `Settings` gains the mappings, each written as its table or removed at the default; the play options carry them to the gamepad reader. Tests: the tables load; invalid names and values are refused; a default mapping removes its table; other keys and comments stay.
3. **Outline.** New `crates/app/src/controller_outline.rs`: the shapes of the outline and their places in a given rectangle, which button a point is on, and the drawing. Tests: each clickable button's place is found at its centre, the body and the triggers find none.
4. **Screen.** `settings_screen.rs` and `screens.rs`: the remapping part as above; `play.rs`: waiting for a press on a thread with `Gamepads::next_press`, ended by the press, "Cancel", leaving the screen or the window closing. Tests: a press sets its button to the clicked one or to none; "Default"; the controller list; leaving stops the wait.
5. **Documents and owner check.** `docs/features.md` with a revision row; B8's entry. The owner, on Linux with the "Generic X-Box pad": sets the pad's X to send X and Y to send Y, saves, and in a game the left trigger with X now acts as on a pad connected to the console (B8); sets a button to nothing; "Default" restores the mapping; after a restart the mapping is kept. Done when the owner reports it.

## Done when

- The tests pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check above is reported.
