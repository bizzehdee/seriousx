# T25: Session state

## Source

- Phase document: [Phase 3](../tasks/task_phase_3.md).
- [Protocol](../docs/protocol.md), steps 3 and 4. Request details: [Session requests](../research/extracts/xbox-xcloud-player-session-requests.md), section "3. Session state".
- Owner's decision of 2026-12-10: the default time limit is 60 seconds, and the caller can change it.

## Scope

In scope:

- The state request, repeated every 500 ms as in the reference, until the state is `Provisioned`.
- A failure: the state `Failed`, with the code and the message of `errorDetails` when the service sends them (shape from `greenlight`).
- A time limit that the caller gives, with the last state in the error.

Out of scope:

- Sending the MSAL token at `ReadyToConnect` (T26). In this task that state is one more state to wait in.
- The default of 60 seconds itself: the subcommand sets it (T28).

## Behaviour

| State | Action |
|---|---|
| `Provisioned` | Return: the session is ready. |
| `Failed` | Return the failure with its code and message. |
| Any other state | Wait 500 ms and ask again, until the time limit. |

A state the client does not know is waited in, as the reference does. The time-limit error names the last state, so an unknown state that never ends is visible.

## Security

- The state name and the failure texts come from the service and reach the terminal. A state name must be printable ASCII without a space, at most 64 bytes, or the response is rejected. A failure code or message that is empty, over 512 bytes or holds a control character is left out, so that the failure itself is still reported.

## Determinism

The wait takes its sleep function and its clock as parameters, so a test runs without a real wait.

## Tests

Against a local server, with made-up values: ready after some polls and the time that passed; a failure with details, without details, with a numeric code, with a message that is not accepted; the time limit with the last state and the number of requests; an unknown state; a state name that is not accepted; HTTP 401 once; another status.

## Done when

- The tests pass on Windows and on Linux, with `fmt` and `clippy` clean.
