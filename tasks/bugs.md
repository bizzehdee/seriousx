# Bugs

### B1: A keyring test sometimes reads "no entry" right after a successful save
- Reported: 2026-12-10
- Status: open
- Observed: On Windows, a unit test of `crates/auth/src/keyring_store.rs` fails at times: `save` succeeds, and the read that follows (`load` or `get_attributes`) reports that the credential does not exist. Seen in `the_windows_credential_stays_on_the_machine` and in `saves_loads_replaces_and_deletes`. 6 failures in about 1,400 runs of the test binary; the failures came in groups, and a later 400 runs had none.
- Expected: A read after a successful save returns the saved value.
- Reproduce: Not reproducible on demand. Run the unit tests of `seriousx-auth` filtered to `keyring_store` several hundred times.
- Diagnosis so far: Parallel tests are not the cause: 2 of 820 runs failed with `--test-threads=1`. A save followed by a read is not enough: a throwaway program did 6,000 such cycles in one process, and 600 runs of two cycles in a new process each, with no failure. Not eliminated: a busy Credential Manager (the documentation of `windows-native-keyring-store` 1.1.0 warns that a read can fail then), and other software on the machine that uses the Credential Manager. The cause is not confirmed, so no code was changed.
- Evidence added 2026-12-10: Four credentials named `seriousx-test-<process ID>-persistence` were found in Credential Manager, each from a run in which that test failed. In those runs the save reported success, the read that followed reported "no entry", the clean-up deletion also found nothing, and the credential existed afterwards. So the write is not lost: for a short time after it, a read and a deletion do not see the credential. The four were deleted by name. This fits the "busy Credential Manager" candidate and does not confirm what makes it busy.
- Effect on the product, if the same happens there: a read directly after a save could find nothing, and a sign-out directly after a sign-in could leave the credential stored while reporting success. The product does neither today: `sign-in` saves and ends, and a later run reads. Not observed in the product; the owner's two runs on 2026-12-10 worked.

### B2: The Xbox (guide) button of the controller does nothing in a session on Windows
- Reported: 2026-12-10, by the owner, after the first run of `seriousx play` with a controller: "the xbox X button in the middle of the controller, doesnt seem to do anything". Every other control worked.
- Status: closed, 2026-12-10: a limit of Windows, with the workaround
- Expected: The guide button opens the console's guide, as on the console itself.
- Reproduce: On Windows, `seriousx play` with an Xbox controller connected to the PC; press the guide button.
- Diagnosis: Candidates were (1) the press never reaches the client, (2) the client's mapping is wrong, (3) the console ignores the Nexus bit. Candidate 1 is confirmed from source: `gilrs-core` 0.6.8's Windows.Gaming.Input backend maps its `GamepadButtons` table (`src/platform/windows_wgi/gamepad.rs`, lines 38 to 51), which has no guide button, and its XInput backend maps none either; `BTN_MODE` is defined in both and never produced. Windows itself also takes the guide button for the Game Bar. Candidates 2 and 3 are not tested: the mapping has a unit test, and the console's handling of the bit is unknown until a press reaches it.
- Workaround already in the client: View and Menu held together send the Nexus bit (`crates/input/src/gamepads.rs`, from the reference).
- On Linux the kernel reports the button as `BTN_MODE`, which `gilrs` maps; not tested.
- Decision, 2026-12-10, by the owner: no new code; View and Menu together stay the way to press the guide button on Windows. The bug closes once the owner has seen that they open the console's guide.
- Closed, 2026-12-10: the owner pressed View and Menu together in `seriousx play`, and the console's guide opened. So the console takes the Nexus bit, which rules out candidate 3.
