# T105: Capture of the console's messages on the message channel

## Spec

[spec-TASK-105](../specs/spec-TASK-105.md)

## Work carried out

1. **Capture.** `seriousx record --capture <folder>` also saves each message that the console sends on the `message` channel, as `message-001.json` and so on, up to 100 in one run. `RecordOptions` has an optional function for these messages; `Capture::save_message` writes the files. Commit `35708cf`.
2. **The owner's run.** `seriousx record --capture captures/run2 --seconds 15` on 2026-12-10. The console sent three messages.
3. **Record.** [The console's messages on the message channel](../docs/decisions/m3-console-messages.md): the fields of the answer to the handshake, of `titleinfo` and of `showlayoutv2`, and the types of their values.
4. **Documents.** [Features](../docs/features.md) and step 8 of [Protocol](../docs/protocol.md).

## Result

- `titleinfo` names the title that runs on the console: its ID, its application ID, a focus flag and a state number.
- `showlayoutv2` names a layout of touch controls.
- Neither needs an answer.

## Deviations from the spec

None.

## Deviation from the task rules

A feature request belongs at the end of the first phase that is not done, which is phase 1. This task is in phase 4, because the capture option belongs to that phase. The owner was told and can move it.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 243 passed, 0 failed | 260 passed, 0 failed |

Three tests are new: the messages reach the capture function in order and those of another channel do not; the files are numbered; the limit of 100 holds. The second part changed documents only, so no test was run for it.

Unverified: the meaning of `focused` and of `state`, when the console sends the messages again, and what other messages a longer session brings.
