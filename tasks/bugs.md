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
- New observation, 2026-12-10, by the owner, in a later session on Linux: the guide button alone does open the guide when held, and a single press works at times when held a little longer than a normal press. So the conclusion above, that the press never reaches the event device, holds only for the short presses of the probe. Not yet observed at the event device: whether a held press appears there as `BTN_MODE`, and how long it must be held. The candidates for the lost short press are (1) the controller sends the guide button only after a hold, (2) `xpad` drops a short press, (3) not yet enumerated. A USB capture (`usbmon`, needs root) would tell 1 from 2. Either way the client cannot see a press that the kernel does not report.
- Probe, 2026-12-10, reading the event device with the arrival time of each event, while the owner pressed A, three quick clicks of the guide button, three medium presses of it, and B: A and B appeared; the three quick clicks did not; the three medium presses did, as `BTN_MODE`, held 350 to 410 ms by arrival time. In an earlier run one press of 60 ms did appear, so there is no fixed threshold. The owner also found that a hold of about 2 seconds opens the console's shutdown menu, as on the console itself, so a held press reaches the console whole. So most quick clicks are lost before the event device, in the controller or in `xpad`; the client cannot see them. Side finding: the first key event after a quiet spell carried a timestamp up to 139 seconds old, though its press and release arrived a fraction of a second apart; hold times taken from event timestamps are wrong for this device.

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

### B6: The console does nothing with the mouse
- Reported: 2026-12-10, by the owner, after T108. The console supports a mouse and has a settings screen for it.
- Status: closed, not a fault of the client
- Observed: With `play --input-device "keyboard and mouse"` on Linux, the keyboard works on the dashboard, and a click holds the pointer in the window, but the console shows no pointer and nothing reacts to the mouse's movement or buttons. The same in the T107 experiment.
- Expected: The console acts on the mouse as it does on a mouse connected to it.
- Reproduce: Run `seriousx play --input-device "keyboard and mouse"`, click in the window, move the mouse and click its buttons.
- Diagnosis: Candidate 1 is confirmed, so 2 to 5 are ruled out. In a session with keyboard and mouse chosen, the owner opened Microsoft Edge on the console, and its pointer followed the mouse sent by the client. A USB mouse plugged into the console gives no pointer and no effect on the dashboard either. The session log showed the keyboard and mouse attached at index 1 and no warning. Candidates were: (1) the dashboard has no pointer even with a mouse plugged into the console, so the dashboard cannot show the fault; (2) the console needs the client to declare a mouse, for example in `/streaming/characteristics/clientdevicecapabilities`, which the client and the reference send empty; (3) the mouse frames' content is wrong: the relative byte, the scale of the movement, or the button bits; (4) the device attached at index 1 with `gamepadChanged` is taken as a gamepad, whose mouse frames are dropped; (5) Remote Play does not pass a mouse on to the console at all.
- Spec: [spec-BUG-6](../specs/spec-BUG-6.md)
- Summary: [summary-BUG-6](../summaries/summary-BUG-6.md)

### B7: The controller's triggers do nothing
- Reported: 2026-12-10, by the owner, during the T80 check, in a game on the console.
- Status: fixed; the owner's check is partly reported
- Observed: With the controller that `gilrs` names "Generic X-Box pad" on Linux, the left and right triggers have no effect in the game. The shoulder buttons, sticks and other buttons work.
- Expected: The triggers act in the game as on a controller connected to the console, with their analogue amount.
- Reproduce: Start a session with that controller and press either trigger in a game that uses them.
- Diagnosis: Candidate 1 is confirmed: `gilrs` maps the pad with its own driver mapping, with no `LeftTrigger2` or `RightTrigger2` button and with the axes `LeftZ` and `RightZ`, so `state_of` read 0 for both triggers. Candidates 2 and 3 do not apply to this pad; candidate 4 cannot explain a trigger that reads 0 at full press. Candidates were: (1) `gilrs` has no SDL mapping for this pad, so it reports the triggers as the axes `LeftZ` and `RightZ`, and `state_of` reads only the buttons `LeftTrigger2` and `RightTrigger2`, which stay at 0; (2) `gilrs` reports the triggers as buttons but with no analogue value; (3) the gamepad report carries the triggers in the wrong place or scale; (4) the game ignores triggers that are not fully pressed.
- Spec: [spec-BUG-7](../specs/spec-BUG-7.md)
- Summary: [summary-BUG-7](../summaries/summary-BUG-7.md)
- Checked after the fix, 2026-12-10: the owner reported that the triggers "seem better", and that the left trigger works held with A. A probe saw the left trigger's axis at -0.36 and 0.90. Not yet reported: that each trigger acts by degrees, and that an untouched trigger does nothing.

### B8: Left trigger with X does nothing in a game
- Reported: 2026-12-10, by the owner, after the B7 fix, in a game on the console.
- Status: fixed by T120's remapping, as the owner chose; checked by the owner on 2026-12-11
- Observed: With the "Generic X-Box pad" on Linux, the left trigger held with A works, and the left trigger held with X does not.
- Expected: Each combination acts as on a controller connected to the console.
- Reproduce: In a game, hold the left trigger and press X.
- Diagnosis: Candidates are: (1) X and Y arrive swapped: `xpad` reports X as `BTN_X`, which Linux defines as `BTN_NORTH`, and `gilrs` with no SDL mapping gives that code to `Button::North`, which the client sends as Y; (2) the game does nothing with X while the left trigger is held; (3) the pad does not report X while a trigger is pressed; (4) the client loses a button change that arrives while a trigger is moving. Candidate 1 is confirmed, so 2 to 4 are ruled out as the cause: a probe saw the owner's X press as `Button::North` (code 307, `BTN_X`, which Linux defines as `BTN_NORTH`) and Y as `Button::West` (code 308), so left trigger with X reached the console as left trigger with Y. The swap comes from `gilrs`'s driver mapping, which names the codes by position, against `xpad`, which uses them for X and Y. The PlayStation drivers report by position, so a swap for every pad that `gilrs` maps by driver would swap theirs. The owner chose to fix it with T120's remapping rather than in the mapping.
- Fix: T120's per-controller remapping. The owner set the pad's buttons that `gilrs` reads as Y and X to send X and Y (`[buttons."Generic X-Box pad"]`, `x = "y"`, `y = "x"`), and in a game the left trigger with X then acted as X. The default mapping is unchanged, so other pads that `gilrs` maps by driver are not swapped.
- Summary: [summary-TASK-120](../summaries/summary-TASK-120.md)

### B9: A session that the console or the service ends shows no reason
- Reported: 2026-12-10, found by the agent while working on T121.
- Status: fixed; closed on the tests, as the owner chose, and not run on the console
- Observed: In `run_live`, a session that the streaming service ends (a keepalive answer of `Ended`) or whose connection the console closes ends the loop without an error, as "End session" and a closed window do. T81's `run_screens` takes every session that ended without an error as ended by the user, so the picker shows no reason.
- Expected: The picker says that the console or the streaming service ended the session.
- Reproduce: Not reproduced; read from the code. Start a session from `seriousx` and turn the console off, or let the service end the session.
- Diagnosis: Read from `crates/app/src/live_session.rs` (the main loop's `Keepalive::Ended` branch and `stream.closed`) and T81's mapping in `crates/app/src/play.rs`. Not run.
- Spec: [spec-BUG-9](../specs/spec-BUG-9.md)
- Summary: [summary-BUG-9](../summaries/summary-BUG-9.md)

### B10: Changing the input device in the settings leaves the window's keyboard and mouse as they were
- Reported: 2026-12-10, found by the agent while starting T112.
- Status: fixed; checked by the owner on 2026-12-10
- Observed: The settings screen of T111 gives the next session the new input device, but the window makes its keyboard and mouse handler only when it opens, and only when the input device is then keyboard and mouse. A session borrows that handler's channel.
- Expected: The next session follows the input device chosen in the settings: keyboard and mouse after choosing them, and only the controller after choosing one.
- Reproduce: Not reproduced; read from the code. (1) Start `seriousx` with a controller as the input device, choose "Keyboard and mouse" in the settings, start a session: the console gets no input, as the gamepad reader has no device for that choice and the window sends no keys. (2) Start with keyboard and mouse, choose a controller: the controller works, and the window still sends keys and holds the pointer on a click.
- Diagnosis: Read from `crates/app/src/play.rs`: `PlayWindow::open` makes `WindowKeyboardMouse` from `options.input` once; `save_settings` changes only `PlayOptions.input`; `stream_console` lends the session the receiver that `run_screens` was given at the start. Not run.
- Spec: [spec-BUG-10](../specs/spec-BUG-10.md)
- Summary: [summary-BUG-10](../summaries/summary-BUG-10.md)

### B11: The Windows build fails in the settings file writer
- Reported: 2026-12-10, found by the agent while starting T120.
- Status: fixed; checked by a Windows build on 2026-12-11
- Observed: In `crates/app/src/config_edit.rs`, T112 put `use crate::key_bindings::{ClientAction, KeyBindings};` between `#[cfg(unix)]` and `use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};`. The attribute then applies to the new line, and the Unix-only line is built everywhere.
- Expected: The crate builds on Windows, where `std::os::unix` does not exist.
- Reproduce: Not reproduced; read from the code. Build the workspace for a Windows target from `9886a76` or later.
- Diagnosis: Read from the file at `main` (`9886a76`, `46e84ec`). The Linux build and the checks pass, as both lines exist there. A search of the files that T110 to T119 changed found no other `use` placed under a `cfg` attribute by mistake.
- Spec: [spec-BUG-11](../specs/spec-BUG-11.md)
- Summary: [summary-BUG-11](../summaries/summary-BUG-11.md)

### B12: The console's disconnect counts as a lost connection, and reconnect then never ends
- Reported: 2026-12-11, found by the agent in the log of the owner's T96 check.
- Status: fixed; the owner's check is still to come, with T96's
- Observed: In a session from the window, the console sent a `TransactionStart` with the target `/streaming/sessionLifetimeManagement/serverInitiatedDisconnect`, which the client logs as not handled. About a second later the data channels closed and the session ended with `ending=ConnectionLost`, so T96's reconnect started. Each try became ready, showed about 2 seconds of picture (124 to 159 frames), and got the same message from the console about 2 seconds after the handshake. Because each try showed a picture, the count of tries started again each time: the log shows 8 tries, all "try 1 of 3", until the window was closed.
- Expected: A disconnect that the console asks for ends the session as one ended by the streaming service, which T96 does not reconnect. The reference answers the message with `TransactionComplete` and closes the connection. A try that loses its picture within seconds counts as a failed try, so that the tries end.
- Reproduce: In a session from the window, use the console in person or from another app; the owner did so before the first message.
- Diagnosis: The ending is set to `ConnectionLost` by the transport closing, because the message is not handled (`crates/transport/src/handshake.rs`). The reset of the count is `Reconnect::after`, which resets on any picture (`crates/app/src/reconnect.rs`).
- Spec: [spec-BUG-12](../specs/spec-BUG-12.md)
- Summary: [summary-BUG-12](../summaries/summary-BUG-12.md)
- Later: the reconnect part, 3 tries in all, was replaced on 2026-12-11 by B14's rule, as the owner chose: 3 retries 5, 15 and 30 seconds apart, with the count starting again after 60 seconds connected. The handling of the console's disconnect stays.

### B13: On Windows the connection to the console ends a few seconds after each connect
- Reported: 2026-12-11, by the owner, while starting T87.
- Status: closed, not a fault of the client: a second client was streaming from the same console
- Observed: `seriousx` with no command, on Windows at `604fe43` (debug build), started a session on the account's one console. Each time: "Connected", then the warning "frames are dropped until a keyframe arrives" from the `gpu-video` decoder, then "The connection to the console ended." about 10 seconds after the previous start, then a new start by reconnect (T96). Seven cycles in 70 seconds before the owner reported it.
- Expected: The session stays connected, as `seriousx play` did on Windows in M4 to M6.
- Reproduce: On Windows, signed in, with one console on the account: run `target\debug\seriousx.exe`.
- Diagnosis: Candidate 1 is confirmed. B12, found the same day on Linux, shows that the console can announce the end of a session with `serverInitiatedDisconnect`; whether it did in these runs was not logged. The transport code has not changed since M6; it reports the end when ICE reaches `Disconnected` or `str0m` is no longer alive. Candidates were: (1) a second client streaming from the same console, so that each new session takes the console from the other; (2) a fault on Windows in the transport or the network; (3) something the client sends since M6 that makes the console drop it. The owner's Linux machine was running `seriousx` at the same time, and it was in the same loop. With it closed, the Windows session stayed connected, as the owner reported. Each client's reconnect (T96) started a new session after its drop and took the console back, which B14 made endless. See the [learning](../.learnings/one-console-one-stream.md).
- Spec: [spec-BUG-13](../specs/spec-BUG-13.md)
- Summary: [summary-BUG-13](../summaries/summary-BUG-13.md)

### B14: Reconnect never gives up when each try shows a picture and then drops
- Reported: 2026-12-11, found by the agent from the owner's log of B13.
- Status: fixed; not yet run against the console
- Observed: In B13's log the client started seven sessions in a row without giving up. `Reconnect::after` in `crates/app/src/reconnect.rs` sets the tries used back to 0 whenever a session showed a picture, so a session that shows a picture and drops each time gets 3 new tries each time.
- Expected: A connection that drops again and again ends in "gave up", as T96's 3 tries intend, rather than starting sessions on the console without end.
- Reproduce: The unit tests of `reconnect.rs` with a series of `DROPPED` outcomes; or B13's run.
- Diagnosis: Read from the code. The owner chose the rule: at most 3 retries, 5, 15 and 30 seconds apart, and a count that starts again only after 60 seconds connected.
- Spec: [spec-BUG-14](../specs/spec-BUG-14.md)
- Summary: [summary-BUG-14](../summaries/summary-BUG-14.md)

### B15: No sound after a reconnect
- Reported: 2026-12-11, by the owner, while checking B14's fix on Windows.
- Status: open
- Observed: On Windows at `ac3cff2` (debug build), in the window, after the connection was lost and the client reconnected (T96, B14), the stream came back with no sound.
- Expected: The console's sound plays in the session that a reconnect starts, as in the first session.
- Reproduce: In a session from `seriousx`, make the connection drop, for example by starting a session on the same console from another client, and wait for the reconnect.
- Diagnosis: Each session in the window opens a new decoder and output in `stream_console` (`Sound::open`), and drops them when the session ends. Candidates: (1) the output fails to open the second time, which logs "the session goes on without sound"; (2) the output opens but no audio packets reach it in the new session; (3) packets arrive and are decoded, but the output plays nothing; (4) the same happens to any second session in the window, not only after a reconnect. In the owner's second run with a reconnect, on 2026-12-11, the sound came back: the log shows "audio output open" for both sessions and no warning, so candidate 1 did not happen there. Since the commit that closes this spec's work (after `0249ec8`), the `--verbose` log gives, for each session, `audio_packets` in "the session ended", and `decoded` and `skipped` in "the session's sound stopped". For a silent session: no audio packets points to candidate 2; packets decoded with no sound heard points to candidate 3.
- Spec: [spec-BUG-15](../specs/spec-BUG-15.md)
- Summary: [summary-BUG-15](../summaries/summary-BUG-15.md)

### B16: The window's screens are slow to react
- Reported: 2026-12-11, by the owner, on Windows at `ac3cff2` (debug build).
- Status: fixed; checked by the owner on 2026-12-11
- Observed: On the screens of the window (`seriousx` with no command), a click on a dropdown takes a second or so before its list shows, and a click on any button feels delayed before it acts.
- Expected: Each click shows its result at once, as in other programs.
- Reproduce: Run `seriousx`, open the settings window, and click a dropdown.
- Diagnosis: Candidates: (1) the screens loop in `crates/app/src/play.rs` draws once for each input from the window and then waits for the next input; `UiDraw::run` (`ui_draw.rs`) drops egui's `viewport_output`, whose `repaint_delay` asks for another frame, so a popup or a change that egui shows a frame later waits for the next input, such as a mouse move; (2) each frame is slow in the debug build; (3) the input waits between the window thread and the draw thread. Candidate 1 is confirmed: the owner reported that a dropdown's list shows as soon as the mouse moves after the click, so 2 and 3 are ruled out as the cause of the wait.
- Spec: [spec-BUG-16](../specs/spec-BUG-16.md)
- Summary: [summary-BUG-16](../summaries/summary-BUG-16.md)

### B17: The window is white at first on Windows
- Reported: 2026-12-11, by the owner, during T87, on Windows at `6fd3aa7` (debug build).
- Status: fixed; the owner's check is pending
- Observed: `seriousx --verbose` opens a window that shows white before its first screen. The owner does not remember it on Linux.
- Expected: The window shows the client's own screen from the start, as the loading screen of T121 intends.
- Reproduce: On Windows, run `target\debug\seriousx.exe`.
- Diagnosis: Candidate 1 is confirmed by elimination. `PlayWindow::open` in `crates/app/src/play.rs` creates the window visible (`window_attributes` sets no visibility), and the first frame comes only after the stream thread has chosen the GPU and made the decoder and renderer. In the owner's log that took 0.74 seconds after the UI font was loaded. Candidates: (1) Windows paints a visible window's client area white until the first frame is presented, while Wayland shows no window until its first frame; (2) the first frame waits for more than the GPU, such as the check of the stored sign-in, which ended 0.71 seconds later in the same log. The owner reported about a second of white, then the loading screen: the length of the GPU's set-up, and the loading screen comes before the check of the stored sign-in ends, which rules out candidate 2.
- Spec: [spec-BUG-17](../specs/spec-BUG-17.md)
- Summary: [summary-BUG-17](../summaries/summary-BUG-17.md)

### B18: Back to windowed, the window keeps nearly the size of the screen
- Reported: 2026-12-11, by the owner, while T135's notice was being written.
- Status: fixed; the owner's check is pending
- Observed: Switching from windowed to full screen and back to windowed leaves the window close to the size of the screen, not the size it had before.
- Expected: Back to windowed, the window has the size and position it had before the switch.
- Reproduce: Run `seriousx`, press F11 until the window fills the screen, then press it until it is windowed again.
- Diagnosis: Candidate 1 is tested by the fix, which keeps the windowed size and position and gives them back. Candidates: (1) `ModeSwitch` in `crates/app/src/window_mode.rs` sets `winit`'s full screen to none and does not set the earlier size, and the system keeps the size the window had while it filled the screen; (2) the system restores a maximised state rather than the earlier size.
- Spec: [spec-BUG-18](../specs/spec-BUG-18.md)
- Summary: [summary-BUG-18](../summaries/summary-BUG-18.md)

### B19: The window mode notice breaks over several lines
- Reported: 2026-12-11, by the owner, on T135's notice.
- Status: fixed; the owner's check is pending
- Observed: The notice that names the window mode after a switch shows its short text over several lines.
- Expected: The notice is one line.
- Reproduce: Run `seriousx` and press F11.
- Diagnosis: Candidate 1 is confirmed by a test of the layout: "Exclusive full screen" after "Fill the screen" was two lines high. Candidate: the notice's `egui::Area` gives its label a narrow width, so egui wraps the text; `ModeNotice::show` in `crates/app/src/mode_notice.rs` does not turn wrapping off.
- Spec: [spec-BUG-19](../specs/spec-BUG-19.md)
- Summary: [summary-BUG-19](../summaries/summary-BUG-19.md)

### B20: The log says no FFmpeg was found when one was found but cannot be loaded
- Reported: 2026-12-11, by the owner, after T128's measurement on Windows failed.
- Status: fixed
- Observed: With a 32-bit FFmpeg 9 in a folder of the user's `PATH`, the client's reason is "no FFmpeg 4.4 to 9.1 libraries were found". A probe that loads the same files with the same flags gets Windows error 193 ("not a valid Win32 application"): the DLLs are 32-bit (machine `014C`) and the client is 64-bit.
- Expected: The reason says that an FFmpeg was found and why it cannot be loaded, without its path. A later folder of `PATH` that holds a usable FFmpeg is still tried. The owner added on the same day: a 32-bit FFmpeg is refused with a message that directs the user to install a 64-bit one.
- Reproduce: Put a 32-bit FFmpeg shared build's `bin` folder on `PATH` and run `cargo test -p seriousx-decoder-ffmpeg --test recorded_stream -- --ignored an_installed`.
- Diagnosis: Confirmed by reading the code and by the probe. `open` in `crates/decoder-ffmpeg/src/library.rs` on Windows takes only the first folder of `PATH` with both files, and turns the loader's error into "nothing here" (`.ok()?`), so `load` reports the same reason as when no file exists. T129's spec asks the log to say why no FFmpeg was used.
- Spec: [spec-BUG-20](../specs/spec-BUG-20.md)
- Summary: [summary-BUG-20](../summaries/summary-BUG-20.md)

### B21: The stream hitches on the Windows laptop when a system sound plays or a program uses the processor briefly
- Reported: 2026-12-11, by the owner: "i keep getting hitches on this laptop that i didnt get on the desktop yesterday. seems to happen when i get system sounds trying to play, or when something seems to want to use the cpu for a second, nothing taxing".
- Status: open
- Observed: Short hitches in the live stream on the Windows target machine, a laptop, at moments when Windows plays a system sound or another program uses the processor for a moment. Not seen on the desktop the day before.
- Expected: The stream plays smoothly through system sounds and short bursts of work by other programs.
- Reproduce: Not yet on demand. Run `seriousx` on the laptop, start a session, and trigger a system sound.
- Owner's answers, 2026-12-11: both machines wired; the laptop on its charger; during a hitch the picture freezes, the sound cuts out, the controller lags, and the F3 overlay shows a jump.
- Diagnosis so far: Candidate 1 (Wi-Fi) is ruled out: both machines are wired. Candidate 2 holds only through the power plan, since the laptop was on its charger. Picture, sound and input all stop together, and the audio output runs on its own thread (`cpal`'s callback), so the sound cutting out means audio packets stopped arriving or being handled: the stall is upstream of both outputs, in the network path or in the client's receive loop, not in candidate 4's audio output alone. Candidates left: (2) the power plan; (3) presentation through the Intel GPU blocking the loop; (5) the decoder or draw waiting on the processor; (6) the laptop's wired network adapter or its driver delaying packets when the processor is busy. Next: which overlay line jumps during a hitch (decode, present or frames per second), and a log with `--verbose` that marks the time of a hitch.
- Evidence added 2026-12-11, from a `--verbose` log of a live session on the laptop (T142's figures, 5-second lines): for two minutes every stage stayed under 12 ms. Then one line: `present_max_ms=729.9` (decode max 2.7 ms), 51.4 frames per second in place of 61, the sound's buffer at 175 ms with 1 underrun; 1.6 seconds earlier the log has "frames are dropped until a keyframe arrives" and a keyframe request.
- What it shows: one frame took about 730 ms between the decoder's picture and its hand-over to the display, so the stall is in the present stage: `Screen::show` running the UI, `pre_present_notify` and `WgpuRenderer::present`. That stage runs on the stream's thread, which also reads the UDP socket (`crates/transport/src/webrtc.rs` stamps `received_at` when it reads) and feeds the sound. So, while it waited, no packet was read (the socket's buffer overflowed, a frame was lost, and a keyframe was asked for), and no sound was fed (the device ran dry, then the backlog filled the buffer to 175 ms). That explains the picture, the sound and the input stopping together, and why decode looks normal: a frame's arrival is stamped only when the thread reads it. Candidates 4 and 6 are ruled out as causes: the decoder, the network and the audio output were not where the time went.
- Candidates left, inside the present stage, none tested: (A) `get_current_texture` waits for a surface texture, as can happen when the NVIDIA GPU draws and the Intel GPU drives the laptop's screen and the system's compositor is busy (a notification with a system sound); (B) the UI's run; (C) the submit or `queue.present`. Next: time each part and log any that takes longer than a frame.
- A second, separate weakness: any stall of the stream's thread longer than the socket's buffer holds (tens of milliseconds at 17 Mbit/s) loses packets, because the socket is read on that same thread.
- Spec: [spec-BUG-21](../specs/spec-BUG-21.md). Step 1, on 2026-12-11: each part of presenting is timed, and one slower than a frame (17 ms) is logged as the warning "a step of presenting was slow" with its name: "hand over the decoder's picture" (D), "run the UI" (B), "notify the window", "render and present", and inside the renderer "acquire the surface texture" (A), "draw and submit" and "present the surface texture" (C). Waiting for the owner's next hitch with this build.
- Evidence added 2026-12-11, from a second `--verbose` log on the laptop with step 1's build (about 5 minutes, 61 lines of figures); the owner found the hitch hard to bring about. No "a step of presenting was slow" warning at all, so the 730 ms stall did not recur and its step is still unnamed. Two other events:
  - 14:00:20 to 14:00:25: the sound alone. One underrun, and the sound's buffer went from 40 ms to 174 ms, while the video stayed at 61 frames per second with every delay under 8 ms. The extra buffer then drained over about 30 seconds (151, 125, 100, 75, 49, 39 ms), so for that half minute the sound ran up to about 135 ms behind the picture. The output device stopped taking samples for a moment, or the playout refilled past its level after running dry, and the playout's gentle rate change is slow to recover. This fits "when I get system sounds" for the sound, and is not the present stage.
  - 14:02:59 to 14:03:09: 18.9 frames per second over 10 seconds, 5.2 Mbit/s, no sound, then a lost frame and a keyframe request, and the session stopped at 14:03:13. No slow step: frames did not arrive. Not yet known whether the owner was ending the session then.
- The owner's answers, 2026-12-11: a system sound played at about 14:00:20; at 14:03 the owner was ending the session, so that event is not a hitch.
- Why the sound stays behind for half a minute (confirmed by reading `crates/audio/src/playout.rs`): the playout keeps its 40 ms level only by playing at most 0.5 % fast (`MAX_RATE_OFFSET`), and drops samples only above 200 ms (`MAX_LEVEL`). 135 ms too much at 0.5 % takes 27 seconds to play away, as the log shows. Why the level jumped is not confirmed: the likeliest candidate is that the system sound made Windows's audio engine stop calling the output for a moment while packets kept arriving.
- T144, as the owner chose: "Audio Catch Up", by default dropping the late sound at once when more than 100 ms waits, or playing it 5 % fast. The 730 ms stall of the first log stays open, with step 1's timing in place.
- Evidence added 2026-12-11, from a third log on the laptop, with step 1's build: the owner reproduced the hitch. Between 18:44:50 and 18:45:05: five "frames are dropped until a keyframe arrives", and 22 "a step of presenting was slow" warnings, of three different steps: "run the UI" (596, 86, 58 and 22 ms), "acquire the surface texture" (18 to 264 ms, eight times) and "draw and submit" (45 ms). The log has no figure lines, so it was not taken with `--verbose`.
- What it shows:
  - No one step holds the stall. "Run the UI" is processor work only, running egui and building its triangles, with no wait in it, and it took 596 ms. The surface and the draw were slow within the same seconds. The likelier reading is that the stream's thread, or the whole machine, did not run, not that one step waited. Candidates A, B and C are not ruled out, but none explains the others.
  - Frames were lost before any slow step: the first three keyframe warnings, at 18:44:50.0, 18:44:50.3 and 18:44:53.9, come with no step slower than 17 ms. So in this hitch the loss did not come from a stall in presenting. It came from upstream: the network, the adapter or its driver, or a stall of the stream's thread outside the timed steps, in decoding or reading the socket.
- Candidates now: (7) the whole machine stalls for a moment, for example a driver holding the processor in its interrupt handling (on laptops often the audio, network, power or graphics driver), which would delay the network adapter's packets and every thread at once, and would fit "when I get system sounds"; (6) again, the adapter or its driver losing packets; (8) the stream's thread alone stalls, outside the timed steps. To tell 7 and 8 apart, a second thread that only measures how late it wakes: if it is late at the same moments, the stall is not the client's work.

### B22: Settings and Sign out move when the console list appears
- Reported: 2026-12-11, by the owner: "i dont like that the settings + sign out buttons move when the console button pops in, they should either be above it, or somewhere else entirely in a fixed positon".
- Status: closed, 2026-12-11: fixed, and checked by the owner ("Looks right")
- Observed: On the console picker, "Settings" and "Sign out" sit under "Asking for the consoles on the account" while the list loads, then jump down when the console buttons appear.
- Expected: The two buttons stay in one place on the picker whatever it shows.
- Reproduce: Run `seriousx` signed in, and watch the picker as the console list arrives.
- Diagnosis: Confirmed by reading the code. `screens::show` draws the picker's text and console buttons (`show_picker`), then the row of "Settings" and "Sign out" below them, so the row moves down by the height of the list, and of the line naming why the last session ended.
- Spec: [spec-BUG-22](../specs/spec-BUG-22.md)
- Summary: [summary-BUG-22](../summaries/summary-BUG-22.md)

### B23: The native Linux reader ignores dropped events, so a release can be lost
- Reported: 2026-12-11, found by the agent in a review of T149 that the owner asked for; the owner called it a relevant finding.
- Status: fixed; not checked on a controller, as an overflow cannot be brought about on demand
- Observed: `Device::apply` in `crates/controllers-native/src/linux.rs` handles `EV_SYN` only as `SYN_REPORT`. When the kernel's event buffer for the device overflows it sends `SYN_DROPPED`; the reader goes on applying the partial events and never reads the device's state again.
- Expected: As SDL does ([extract](../research/extracts/sdl-linux-joystick-evdev.md)): after `SYN_DROPPED`, ignore events until the next `SYN_REPORT`, then read every button (`EVIOCGKEY`), axis and hat (`EVIOCGABS`) again, so that a release lost in the overflow does not leave a button held on the console.
- Reproduce: Not reproduced; read from the code. An overflow needs the reader thread to fall behind the device.
- Diagnosis: Confirmed by reading the code.
- Spec: [spec-BUG-23](../specs/spec-BUG-23.md)
- Summary: [summary-BUG-23](../summaries/summary-BUG-23.md)


### B24: The native Linux reader does not read buttons and the d-pad when a controller connects
- Reported: 2026-12-11, found by the agent in the same review; the owner called it a relevant finding.
- Status: fixed; to be checked on a controller in the owner's run of T149
- Observed: `Device::open` reads each axis's value with `EVIOCGABS`, but starts every button and hat as released: it does not read `EVIOCGKEY`, nor the hat axes' values.
- Expected: The reading at connection is the controller's state at that moment, buttons and d-pad included.
- Reproduce: Not reproduced; read from the code. Hold a button while the controller connects with "Native" chosen: it reads as released until it changes.
- Diagnosis: Confirmed by reading the code.
- Spec: [spec-BUG-24](../specs/spec-BUG-24.md)
- Summary: [summary-BUG-24](../summaries/summary-BUG-24.md)


### B25: The controller database's lookup takes a mapping of another bus
- Reported: 2026-12-11, found by the agent in the same review; the owner called it a relevant finding.
- Status: fixed on Linux; the Windows call is checked by reading only
- Observed: `Database::find` in `crates/controllers-native/src/database.rs` falls back from the exact GUID to the same vendor and product on the same bus, then on any bus. On Linux a controller's buttons are numbered by its driver, which can differ between USB and Bluetooth for the same vendor and product, so another bus's line can name the wrong buttons.
- Expected: No mapping from another bus; a controller with no line for its bus is read by the kernel's layout, as one the database lacks.
- Reproduce: Not reproduced; read from the code.
- Diagnosis: Confirmed by reading the code; no controller has been found yet whose layouts differ.
- Spec: [spec-BUG-25](../specs/spec-BUG-25.md)
- Summary: [summary-BUG-25](../summaries/summary-BUG-25.md)


### B26: The native Linux reader numbers buttons and hats differently from SDL
- Reported: 2026-12-11, found by the agent in the same review; the owner called it a relevant finding.
- Status: fixed; not checked on a controller that reports a key code
- Observed: `Layout::of` in `crates/controllers-native/src/linux.rs` numbers the buttons from `BTN_JOYSTICK` to `KEY_MAX` inclusive and then from `BTN_MISC`, and counts every hat axis as a hat. SDL, whose numbering the database's lines use, numbers to `KEY_MAX` exclusive and then from code 0, keyboard codes such as `KEY_BACK` and `KEY_RECORD` included; counts a hat pair as a hat only when its axes look digital, and otherwise as two axes; and counts axes below `ABS_MAX` exclusive ([extract](../research/extracts/sdl-linux-joystick-evdev.md)).
- Expected: The same numbering as SDL, so that a database line that names a key-coded button (for example a Bluetooth controller's Share button reported as `KEY_RECORD`) reads it, and the indices after it are right.
- Reproduce: Not reproduced on a controller; read from the code against SDL's source at `d9b6d25f`.
- Diagnosis: Confirmed by reading both.
- Spec: [spec-BUG-26](../specs/spec-BUG-26.md)
- Summary: [summary-BUG-26](../summaries/summary-BUG-26.md)


### B27: The native backend lists controllers by another name than it reports them
- Reported: 2026-12-11, found by the agent in the same review; the owner called it a relevant finding.
- Status: fixed
- Observed: On Linux, `Event::Connected` names a controller by the kernel's name (`EVIOCGNAME`), while `NativeControllers::controllers()` lists it by the database line's name (`Reader::publish`). The two differ for a controller the database knows.
- Expected: One name, the kernel's, as the input system chooses and remaps controllers by the name of `Event::Connected`.
- Reproduce: Not reproduced; read from the code. Nothing outside the crate calls `controllers()` yet.
- Diagnosis: Confirmed by reading the code.
- Spec: [spec-BUG-27](../specs/spec-BUG-27.md)
- Summary: [summary-BUG-27](../summaries/summary-BUG-27.md)

### B28: The window, the taskbar and the program show the system's default icon, not the logo
- Reported: 2026-12-11, by the owner: "windows taskbar, and the window icon both have the default windows icon, rather than the app icon. same for the gnome taskbar".
- Status: fixed
- Observed: On Windows the title bar and the taskbar button show Windows' default program icon. On GNOME the taskbar shows the default icon.
- Expected: Each shows the SeriousX logo ([logo.md](../docs/design/logo.md)).
- Reproduce: Start `seriousx` on Windows or on GNOME and look at the window and the taskbar.
- Diagnosis: Confirmed by reading the code and the packages. No icon exists in any form but `docs/design/logo.svg`. The window is made without an icon (`window_attributes` in `crates/app/src/play.rs`), `seriousx.exe` has no icon resource, and the deb, rpm and tar packages install no desktop file and no icon. On Wayland `winit` 0.30.13 drops a window's icon (`set_window_icon` is empty in `src/platform_impl/linux/wayland/window/mod.rs`), so GNOME finds the icon only through an installed desktop file named after the window's application ID.
- Spec: [spec-BUG-28](../specs/spec-BUG-28.md)
- Summary: [summary-BUG-28](../summaries/summary-BUG-28.md)
