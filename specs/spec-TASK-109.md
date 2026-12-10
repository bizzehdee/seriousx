# T109: Choice of the input device

## Source

- Phase document: [Phase 7](../tasks/task_phase_7.md).
- Features served: [Gamepad input and rumble](../docs/features.md#gamepad-input-and-rumble) and [Command-line tool](../docs/features.md#command-line-tool). The setting is in [Data](../docs/data.md).
- Owner's decisions of 2026-12-10: a controller is named by the name the system reports, and `seriousx controllers` lists the names; the setting is `input_device` in the `[input]` table of `seriousx.toml`, and `--input-device` of `play` replaces it for one run; while the named controller is not connected, the client sends no gamepad input and waits for it; the value "keyboard and mouse" is T123.

## Scope

In scope:

- The choice of the followed controller in `input`: the first controller, or the first controller with a given name.
- The `[input]` table and its key `input_device` in `crates/app/src/config.rs`.
- The option `--input-device <NAME>` of `play`.
- The subcommand `seriousx controllers`.
- The Command-line tool entry in `docs/features.md`.

Out of scope:

- The value "keyboard and mouse" (T123).
- A choice made in a window (the settings window, phase 8).
- Telling apart two controllers with the same name: the first is followed.
- `record` and `session`, which read no input.

## Units of work

1. **Choice in `input`.** In `crates/input/src/gamepads.rs`, add `pub enum DeviceChoice { FirstController, Named(String) }`, `FirstController` by default. Add `fn name(&self) -> &str` to the trait `Controls`. Add `chosen<K, D: Controls>(choice: &DeviceChoice, devices) -> Option<K>`: for `FirstController` the result of `first_controller`; for `Named(name)` the first controller whose name equals `name` exactly. `Gamepads::new` takes a `DeviceChoice` and follows `chosen`; when the choice is `Named` and nothing is followed, it logs a warning that names the setting and the name and says the client waits for it. On `Connected`, a device is followed when none is followed and `chosen` accepts it; after the followed device disconnects, the next is `chosen` among the others. Add `pub fn controller_names() -> Result<Vec<String>, GamepadError>`, the names of the connected controllers in the order `gilrs` lists them. Tests with made devices: a named choice follows the controller of that name and not an earlier one; a named choice follows nothing when no controller has the name; a named choice does not follow a device of that name that is not a controller; the first-controller choice is unchanged. Done when these tests pass.
2. **Setting and option.** In `crates/app/src/config.rs`, add the table `[input]` with the optional key `input_device`, refused when it is empty or longer than 256 bytes. In `crates/app/src/cli.rs`, add `--input-device <NAME>` to `play`, refused on the same terms. The option replaces the key. `run` loads the configuration of `play` once, before the window opens, and the sign-in uses that loaded configuration rather than loading it again; so an invalid configuration file is now an error for `play --decoder=test-pattern` too. `PlayOptions` gets the `DeviceChoice`, and the gamepad thread passes it to `Gamepads::new`. Tests: the key is read; a file without `[input]` gives no choice; an empty or too long name is refused, in the file and as an option; an unknown key in `[input]` is refused; `play` parses `--input-device`; the option replaces the key. Done when these tests pass.
3. **Subcommand.** Add `seriousx controllers`, which prints each name from `controller_names`, one to a line, or "No controller is connected." when there is none. It needs no configuration file, no sign-in and no network. A failure of `gilrs` is an error with its message. Tests: the subcommand parses; the output for two names and for none. Done when these tests pass.
4. **Documents and checks.** Change the Command-line tool entry in `docs/features.md` from planned to what exists, with its revision row. Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked`. Done when all pass.
5. **Owner check.** On the Linux machine: `seriousx controllers` prints the controller's name; `play --input-device "<that name>"` sends the controller's input; `play --input-device "No such pad"` logs the warning and sends no gamepad input. Done when the owner reports each.

## Done when

- The tests of units 1 to 3 pass, and the workspace checks pass.
- The owner's check of unit 5 is reported.
- `docs/features.md` describes `controllers` and `--input-device` as they exist.
