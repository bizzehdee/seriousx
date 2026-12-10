# T109: Choice of the input device

## Spec

[spec-TASK-109](../specs/spec-TASK-109.md)

## Work carried out

1. **Choice in `input`.** `crates/input/src/gamepads.rs`: `DeviceChoice` (`FirstController` by default, or `Named`), `name` in the trait `Controls`, `chosen`, and `controller_names`. `Gamepads::new` takes a `DeviceChoice`, follows `chosen`, and warns when a named controller is not connected; `next_change` follows a connecting device only when `chosen` accepts it, and chooses the next device with `chosen` after a disconnect. Exported from `crates/input/src/lib.rs`. Tests: `a_named_choice_follows_the_controller_of_that_name`, `a_named_choice_follows_nothing_when_no_controller_has_the_name`, `a_named_choice_does_not_follow_a_device_that_is_not_a_controller`, `the_first_controller_choice_skips_a_keyboard`.
2. **Setting and option.** `crates/app/src/config.rs`: the `[input]` table with `input_device`, held as `InputDeviceName`, which refuses an empty name or one over 256 bytes. `crates/app/src/cli.rs`: `--input-device` on `play`, parsed into the same type; `input_choice` gives the option before the key; `load_config`, `start_with` and `start_signed_in_with`, so that `play` loads its configuration once before the window opens and the sign-in uses it. `crates/app/src/play.rs`: `PlayOptions::input`, passed to the gamepad thread. Tests: `loads_the_input_device`, `a_file_without_an_input_table_names_no_input_device`, `an_empty_or_too_long_input_device_is_refused`, `an_input_device_of_the_longest_length_is_taken`, `an_unknown_key_in_the_input_table_is_refused`, `play_takes_an_input_device`, `play_refuses_an_empty_or_too_long_input_device`, `the_input_device_option_replaces_the_configuration`; the three existing `play` parse tests gained the new field.
3. **Subcommand.** `crates/app/src/controllers.rs` with `list_controllers`, and `Command::Controllers` with `run_controllers` and the error variant `CliError::Gamepads`. Tests: `controllers_takes_no_option`, `each_controller_is_on_a_line_of_its_own`, `no_controller_is_said_so`.
4. **Documents and checks.** The Command-line tool entry of `docs/features.md` describes `controllers` and `--input-device` as they exist, with a revision row.
5. **Owner check.** On the Linux machine, with the keyboard plugged in: `seriousx controllers` printed `Generic X-Box pad` and not the keyboard interface (run by the code agent); `play --input-device "Generic X-Box pad"` followed it and the owner reported that the controller worked; `play --input-device "No such pad"` logged `no gamepad followed` and the warning with `input_device=No such pad`, and the owner reported that the controller did nothing.

## Deviations from the spec

- Unit 2 adds a test the spec did not list, `an_input_device_of_the_longest_length_is_taken`, to pin the limit from the accepted side.
- Unit 4: the Command-line tool entry also says that `play` now reads its configuration before the window opens, so an invalid file stops `play --decoder=test-pattern` too. The spec stated the behaviour but not that the entry would say it.
- Unit 5: `seriousx controllers` was run by the code agent, not the owner; its output needs no judgement.

## Verification

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --workspace --locked`: 405 passed, 0 failed, 4 ignored.
- The owner's check, reported above. Not checked on Windows.

## Follow-up

None.
