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

### B3: The controller gives no input on Linux when a keyboard also reports itself as a joystick
- Reported: 2026-12-10, by the owner, during the first `seriousx play` run on Linux: "gamepad doesnt seem to be giving input". Video and sound worked.
- Status: fixed
- Observed: On Linux, with a PDP Wired Controller for Xbox Series X and a Keychron K10 keyboard on USB, the controller's presses and stick moves have no effect in the session. The log shows `gamepad connected gamepad=Keychron Keychron K10 Version 2 System Control`.
- Expected: The controller drives the console, as it does on Windows.
- Reproduce: On Linux, connect an Xbox controller and a keyboard whose System Control interface udev tags as a joystick (`/dev/input/by-id/*-if02-event-joystick`), then run `seriousx play`.
- Diagnosis: Candidates were (1) the system does not see the controller, (2) its event device is not readable, (3) `gilrs` does not treat it as a gamepad, (4) the client follows another device, (5) input is read but never reaches the console. Candidate 1 is ruled out: the kernel lists it as "Generic X-Box pad". Candidate 2 is ruled out: its event device is readable by the user. Candidate 3 is ruled out: `gilrs` 0.11.2 lists it, with a driver mapping and force feedback. Candidate 4 is confirmed: a probe built against `gilrs` 0.11.2 lists the keyboard's System Control interface first and the controller second. `Gamepads::new` follows the first gamepad listed (`crates/input/src/gamepads.rs`), and a gamepad that connects later is ignored while one is followed. The keyboard interface has no South button, no Start button and no stick axes; the controller has all of them. Candidate 5 is not tested.
- Decision, 2026-12-10, by the owner: no fix now; the choice of the followed device is made in T109 (phase 7). On the same day the owner decided that T109's default, without a setting, follows the first connected device with the A button, the Start button and both sticks. Until then, a workaround: start `seriousx play` with the keyboard unplugged, then plug it back in. A gamepad that connects while one is followed is ignored, so the controller stays followed. Tried by the owner on 2026-12-10: the controller then worked in the session, apart from the guide button (B4). Also works during a session, tried by the owner on 2026-12-10: unplugging the keyboard makes the client follow the controller, and the keyboard plugged back in is then ignored.
- Fixed, 2026-12-10: without a setting, the client now follows the first device with the A button, the Start button and both sticks; the owner's controller worked on Linux with the keyboard plugged in.
- Spec: [spec-BUG-3](../specs/spec-BUG-3.md)
- Summary: [summary-BUG-3](../summaries/summary-BUG-3.md)

### B4: The Xbox (guide) button of the controller does nothing in a session on Linux
- Reported: 2026-12-10, by the owner, after the first run on Linux with the controller followed (B3 workaround): "controller works, everything except for the guide button".
- Status: closed, 2026-12-10: the press does not reach the event device, with the workaround
- Observed: On Linux, with a PDP Wired Controller for Xbox Series X (USB ID 0e6f:02ed) on USB, pressing the guide button alone has no effect in `seriousx play`. Every other control works.
- Expected: The guide button opens the console's guide, as View and Menu together do (B2).
- Reproduce: On Linux, with that controller, run `seriousx play` with the controller followed and press the guide button.
- Diagnosis so far: Candidates are (1) the kernel's `xpad` driver does not report the press for this controller, (2) another program, such as Steam, takes the press first, (3) `gilrs` drops it, (4) the client does not map it, (5) the console ignores it. Candidate 5 is ruled out by B2: the console opened its guide on the Nexus bit. The controller is bound to the `xpad` USB driver, which names it "Generic X-Box pad" and lists `BTN_MODE` among its keys; it has no `hidraw` node. Two probes read button events at the same time, with Steam running: one from the raw event device, one from `gilrs` 0.11.2. A and B appeared in both; three presses of the guide button appeared in neither. So candidates 3 and 4 are ruled out: the press never reaches the event device. An own controller layer on evdev (T122) would not see it either.
- The same probes, run again after the owner quit Steam completely: A and B appeared in both, the guide button in neither. So candidate 2 is ruled out. Candidate 1 remains: `xpad` (kernel 7.0.0-44-generic) does not report the guide press of this controller. Not yet known: whether the controller sends the press over USB at all. A USB capture (`usbmon`) would show it, and needs root.
- Decision, 2026-12-10, by the owner: no USB capture and no new code; View and Menu together stay the way to press the guide button on Linux, as on Windows (B2).
- Closed, 2026-12-10: the owner held View and Menu together in `seriousx play` on Linux, and the console's guide opened.

### B5: The recorded-stream test fails on a recording whose picture size changes
- Reported: 2026-12-10, found by the code agent in T63.
- Status: fixed
- Observed: `each_frame_of_a_recording_gives_its_picture_at_once` in `crates/decoder-gpu-video/tests/recorded_stream.rs` panics with `left: (2560, 1440)`, `right: (1280, 720)` on a recording made on Linux.
- Expected: The test passes on any recording that the console sends, including one whose picture size changes.
- Reproduce: Run the test with `SERIOUSX_H264_SAMPLE` naming a recording that changes size, such as one whose first frames are 1280 by 720 and later ones 2560 by 1440.
- Diagnosis: Candidates were (1) the stream changes size, (2) the decoder reports a wrong size, (3) the test's splitter cuts the stream wrongly. Candidate 1 is confirmed: the recording's sequence parameter sets declare 2560 by 1440 for frames 0 and 1, 1280 by 720 for frames 2 to 12, and 2560 by 1440 from frame 13. Candidate 2 is ruled out for the sizes seen: the decoder gave 1280 by 720 and then 2560 by 1440, in the order of the parameter sets. Candidate 3 is not tested. The test asserts that every picture has the size of the first, which a stream with a new sequence parameter set need not keep. Not known: how often the console changes size at the start of a session.
- Spec: [spec-BUG-5](../specs/spec-BUG-5.md)
- Summary: [summary-BUG-5](../summaries/summary-BUG-5.md)
- Checked after the fix, 2026-12-10: the ignored test passed on a new 1,090-frame recording made on Linux, decoding every frame with no keyframe request. The recording had two different sequence parameter sets; whether they declared different sizes was not checked. The recording was deleted after the run.
