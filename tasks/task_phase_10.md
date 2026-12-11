# Phase 10: Stability (M9)

## Goal

Add reconnect, keyframe recovery and error messages. Test packet loss over Wi-Fi. This phase completes [Stream recovery](../docs/features.md#stream-recovery). The owner must run the acceptance tests against the real console.

## Tasks

- [ ] T96: Reconnect: after the connection drops, the client restores the stream without a restart of the client.
- [ ] T97: An option that forces a decoder error, for the recovery test.
- [ ] T98: Keyframe recovery under packet loss: when a frame cannot be assembled or decoded, the client requests a keyframe and the picture recovers.
- [ ] T99: Error messages: each failure of sign-in, session start, connection and backend selection shows its reason to the user.
- [ ] T100: Packet loss test over Wi-Fi, with the result recorded in `docs/decisions/`. Needs the owner.
- [ ] T101: Acceptance run: a 60-minute session completes, and a forced decoder error recovers without a restart. Needs the owner.
- [ ] T102: Report of the measured delay per stage. Needs the owner.
- [x] T106: Review of every third-party crate that the workspace has added: remove each crate that nothing uses, and list each crate that a small amount of own code could replace, with the size of that code and the packages that would leave the lock file. Report the list to the owner, who decides on each replacement. A crate that handles security, for example TLS, DTLS or the credential store, is not replaced by own code. [Record](../docs/decisions/t106-crate-review.md), [summary](../summaries/summary-TASK-106.md).
- [ ] T125: Read `seriousx.toml` and the window-mode state file with `toml_edit`'s reader in place of `toml`, as the owner chose in T106.
- [ ] T126: An own log writer in place of `tracing-subscriber`, keeping the filter that writes only the workspace's messages, as the owner chose in T106.
- [ ] T127: An own command-line parser in place of `clap`, with the same subcommands, options, help and version text and range checks, as the owner chose in T106.
- [ ] T122: Decision record for an own controller layer in place of `gilrs`, as the owner asked: what each system offers for Xbox controllers (on Windows, Windows.Gaming.Input with trigger rumble, XInput and its undocumented call that reads the guide button, and Microsoft's GameInput; on Linux, evdev from the kernel's Xbox drivers, and hidraw for trigger rumble), what `gilrs` leaves out, the unsafe code each path needs, and the cost of keeping it. The owner decides whether to build it.

## Done when

- A 60-minute session completes.
- A forced decoder error recovers without a restart.
- The measured delay per stage is reported to the owner.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | T106 done: the owner chose to replace `toml`, `tracing-subscriber` and `clap` (T125 to T127) and to keep `wiremock`. |
| 2026-12-11 | Changed | T106: the review is recorded in [t106-crate-review](../docs/decisions/t106-crate-review.md); no crate was unused; four wait on the owner's decision. |
| 2026-12-10 | Added | T122: a decision record for an own controller layer, as the owner asked. |
| 2026-12-10 | Added | T106: review of the added crates for unused and replaceable ones, as the owner asked. |
| 2026-12-10 | Added | Tasks T96 to T102 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M9 of the owner's handover. |
