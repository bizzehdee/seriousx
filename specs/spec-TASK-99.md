# T99: Error messages

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md): each failure of sign-in, session start, connection and backend selection shows its reason to the user.
- The owner's choice on 2026-12-11: when the client cannot start at all, a system message box says why.
- [Learning](../.learnings/session-start-wns-error.md): a start that fails with the service's `WNSError` showed only "The session did not become ready.", and the log had only the top error.

## What already shows a reason

- Sign-in: `screens::failure_reason` (expired, declined, Microsoft not reached, failed) and the notes of `screens::after_check`.
- Listing consoles: "The consoles could not be listed." and "The streaming service lists no console for the account."
- A session that fails or ends: `session_end::reason` and `session_end::after_stream` on the picker, and the reconnect's last line.

## Gaps and behaviour

1. **Startup.** When `seriousx` or `seriousx play` ends with an error before or instead of its screens (the window, the GPU, backend selection, the configuration file, the stored sign-in of `play`), a system message box, titled "SeriousX", gives one plain sentence and "Run `seriousx --verbose` in a terminal for the details."; standard error keeps the whole error as now. The sentences:
   - The window: "The window could not be opened."; its surface: "The GPU cannot draw in the window. Check the graphics driver."
   - No GPU: "No GPU on this computer can draw the window. Check the graphics driver."; a failed device: "The GPU stopped working. Check the graphics driver."
   - An unknown decoder or renderer: "The decoder named in seriousx.toml or on the command line is not in this build." (and likewise for the renderer).
   - No decoder works: "No video decoder works on this computer. Installing FFmpeg adds one that decodes without the GPU's video decoder."; no renderer: "No renderer works on this computer. Check the graphics driver."
   - The configuration file: "The configuration file could not be read." with the error's own line, which names the file and the line.
   - A session of `play` that fails: the picker's sentence (`session_end::reason`).
   - Anything else: "SeriousX could not start."
   - On Linux, `rfd` shows the box with `zenity`; where `zenity` is missing, only standard error has the error.
2. **Session start.** A start that the service reports failed with the code `WNSError` gives "The streaming service could not reach the console. It may be asleep and unable to wake: turn it on and try again."; any other code keeps "The session did not become ready.".
3. **Stored sign-in.** One that cannot be checked because Microsoft could not be reached gives "Microsoft could not be reached, so the stored sign-in could not be checked." in place of "The stored sign-in could not be used.".
4. **Log.** When the service reports that a session failed, the log names its code and message ("the streaming service gave its reason"). Not the whole chain of causes: the transport's causes can hold the text of a network candidate, and so an address, which the log must not have.

## Units of work

1. `crates/app/src/startup_error.rs`: the sentence for each error and the message box; `cli::run` shows it for `seriousx` and `seriousx play`. Tests: each sentence.
2. `session_end::reason`, `screens::after_check`: the new sentences. Tests.
3. `session_end::service_reason` gives the service's code and message of a failed session; `play.rs` logs them. Tests.
4. `docs/features.md` (User interface), revision rows.

## Done when

- The tests and the Windows and WSL checks pass.
- On Windows, a forced startup failure shows the box: `seriousx play --decoder no-such-decoder`.
