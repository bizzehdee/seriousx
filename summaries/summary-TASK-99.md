# T99: Error messages

## Spec

[spec-TASK-99](../specs/spec-TASK-99.md)

## Work carried out

1. **Startup.** `crates/app/src/startup_error.rs`: one sentence for each way that `seriousx` or `seriousx play` can end with an error (the window, its surface, the GPU, each backend selection failure, the configuration file, the stored sign-in, a session of `play`, anything else), and a system message box through `rfd` with that sentence and "Run `seriousx --verbose` in a terminal for the details." `cli::run` shows it for those two runs only; standard error keeps the whole error.
2. **Session start.** `session_end::reason` gives "The streaming service could not reach the console. It may be asleep and unable to wake: turn it on and try again." for the service's code `WNSError`; `session_end::service_reason` gives the service's code and message, which `play.rs` logs as "the streaming service gave its reason".
3. **Stored sign-in.** `screens::after_check`: "Microsoft could not be reached, so the stored sign-in could not be checked." when the check failed on the network.
4. **Docs.** `docs/features.md` (User interface).

## Deviations from the spec

- The spec first said to log each failure with its whole chain of causes. The transport's causes can hold a network candidate's text, and so an address, which the log must not have; the log names only the service's code and message of a failed session. The spec was changed to say so before the code was written.

## Verification

- New tests: each startup sentence and the message's text; the WNS sentence and that another code keeps the old one; the service's code and message; the stored sign-in sentence for a network failure.
- `seriousx play --decoder no-such-decoder` on Windows printed the error and waited on the message box until the 6-second timeout ended it (exit 124).
- Windows checks passed (645 tests); WSL checks passed (669 tests).

## Not verified

- The message box seen by the owner, on Windows and on Linux with `zenity`.
- The WNS sentence against the console: it needs the console in the state that gave the error.

## Follow-up

None.
