# T120: Controller button remapping

## Spec

[spec-TASK-120](../specs/spec-TASK-120.md)

## Work carried out

1. **Mapping.** New `crates/input/src/button_map.rs`: the 15 buttons in order with their file names (`ALL_BUTTONS`, `Button::name`, `Button::named`), `ButtonMap` (a console button or none for each controller button, the default its own) and `ButtonMaps` by controller name. `gamepads.rs`: `state_of` applies the followed controller's mapping, a console button pressed while any controller button that sends it is, and View with Menu still makes Guide after the mapping; `Gamepads::new` takes the mappings and logs whether the followed controller is remapped; `Gamepads::next_press` gives the next controller button pressed, before any mapping. Tests: the names; a swap, two to one, none; Guide after the mapping; a `gilrs` button as its controller button.
2. **File.** `config.rs`: `[buttons."<name>"]` tables, checked (name of 1 to 256 bytes, known buttons, known values or `"none"`), a default table dropped. `config_edit.rs`: `Settings.button_maps`, written as the `[buttons]` table, or removed when every mapping is the default. `cli.rs` and `play.rs`: the options carry the mappings to the gamepad reader. Tests: loading, refusals, writing.
3. **Outline.** New `crates/app/src/controller_outline.rs`: an Xbox One controller drawn with lines (a smooth closed body, triggers, the sticks' rims, the 15 buttons) scaled into the space given, which button a point is on, the senders under each button, a faint button that none sends, the waited-for and the just-pressed buttons filled. Tests: each button found at its centre and none on the body or triggers.
4. **Screen.** `settings_screen.rs`: "Controller buttons" with "Change"; the remapping view with the controller list (connected, then mapped), the outline, "Nothing", the line of what to do, the line of the last press, the changes, "Save", "Cancel", "Default" and "Back". `screens.rs` and `play.rs`: while the outline is shown, a thread reads the controller's presses with `Gamepads::next_press`; each press is shown, and set while a click waits for one; the log names each press by its button name. Tests: the controller chosen, a press set to a button or nothing, a second click, a failed read, a press shown for a moment, a default mapping not saved.
5. **Documents.** `docs/features.md` with a revision row; B8's entry; the learning `.learnings/gilrs-driver-mapping-on-linux.md` extended.

## Deviations from the spec

- After the owner's first check felt clunky and some presses seemed not to register, three changes were made, as the owner chose: one reader runs for the whole time the outline is shown, in place of one for each click; each press lights up on the outline for 1.2 seconds with a line naming it; and "Save" is on the outline's screen too. The log of the second check had every press, set as clicked, and none missing.
- A second click on the waited-for button keeps waiting, where the spec had it stop; "Cancel" stops it. A click taken twice can then not end a wait. Whether that happened in the first check is not known: its log did not name presses.
- B11, a Windows build defect from T112, was found while starting this task and fixed in a commit of its own (`8a0ff6d`).
- Unverified: a button set to "Nothing" in a session, and the mapping after a restart with "Default" restoring it. The owner checked the B8 fix in a game and the press feedback; the tests cover "Nothing", loading and "Default".

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- `cargo test --workspace --locked`: 588 passed, 0 failed, 4 ignored (571 before).
- The owner, on GNOME (Wayland) with the "Generic X-Box pad": with Y and X swapped, the left trigger with X acts as X in a game (B8 fixed), and every press lit up on the outline. Logs: sessions followed the pad with `remapped=true` after the swap was saved; the second check logged six presses, each set as clicked. The logs were deleted.

## Follow-up

- The two unverified checks above, when the owner next uses the remapping.
