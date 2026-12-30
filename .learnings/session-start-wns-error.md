# A session start that fails at once with `ErrorCallingWNS`

Established: 2026-12-11, from the owner's console in Connected Standby, with the client at commit `3b1998c`. Cause on the console's side not confirmed.

The service accepts the start request and then reports the session failed about 80 ms later. The state request gives:

`Xccs : ErrorCallingWNS : Send command failed : State WaitingForServerToRegister (code WNSError)`

- **The window and the commands fail alike.** `seriousx session` failed with this error at the same time as the window, and both build the same start request (`SignallingClient::start_session`). It is not a difference between the two paths.
- **Read it as the service failing to reach the console.** WNS is Windows Push Notification Services. The reading is that the console has not registered its push channel, so the service cannot ask it to start. Waking from Connected Standby worked before ([A9](../docs/decisions/a9-wake-from-sleep.md)), so the registration can lapse.
- **The window showed only "The session did not become ready."** and the log had only the top error. The service's reason is in the error's source chain; `seriousx session` prints it with "caused by:". Since T99 the picker says "The streaming service could not reach the console. It may be asleep and unable to wake: turn it on and try again.", and the log has "the streaming service gave its reason" with the code and message.

Read when a session start fails within a second, or when writing the error messages of T99.

## Seen again on 2026-12-21

- The release binary failed three starts in a row with the same reason. The console was then turned on by hand, and starts still failed at once with it.
- A few minutes later, after a rebuild, a start connected. The start request (`crates/signalling`) had not changed since 2026-12-12, and sessions had worked many times since. So the rebuild is unlikely to be what fixed it, but the old binary was overwritten and it was not retried to rule that out.
- So turning the console on does not clear the error at once. Read "WaitingForServerToRegister" as the console still registering with Xbox Live, and wait a few minutes before suspecting the client. If it lasts, a full restart of the console (power held for 10 seconds) and the console's "Test remote play" are the next steps. Neither was needed this time.

## Seen again on 2026-12-30

- This time on an Xbox One. The start failed about 100 ms after the request, and the client asked for the console list and its installed games before and after it with success. So the account and the sign-in worked; only the push to the console failed.
- An answer to `installedApps` does not show that the console is awake: whether the service answers it from a stored list is unchecked.
