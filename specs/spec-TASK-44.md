# T44: Fixtures of the SDP answer and of the ICE reply

## Source

- Phase document: [Phase 4](../tasks/task_phase_4.md).
- [Risks](../docs/risks.md), K2: "Keep recorded responses as tests."
- The owner's decision of 2026-12-10: add a capture option to `record`, so that one more run gives the material.

## Scope

The task has two parts. The second needs a run by the owner.

Part 1, the capture:

- `SignallingClient` can hand the raw body of the console's reply in the SDP exchange and in the ICE exchange to a function that the caller gives. Without one, nothing changes.
- `seriousx record --capture <folder>` creates the folder and saves each of the two bodies in it as a file.

Part 2, the fixtures, after the owner's run:

- The agent reads the two files on the owner's machine, and writes fixtures in which every network address, the ICE user name and password, and the certificate fingerprint are replaced with made-up values.
- The owner sees the fixtures before they are committed.
- Tests read the fixtures with the client's parsers, and with `str0m` for the answer.

Out of scope:

- The other replies of the streaming service: the console list and the session (T29).
- The requests. They carry the streaming token.

## Why a function and not a return value

The two exchanges return what the client uses: the SDP text and the parsed candidates. A fixture needs the body as the service sent it, which only the request code sees. A function that the caller gives adds one optional field and leaves every signature as it is.

## Security and privacy

- A captured reply holds the console's network addresses, and the ICE password and certificate fingerprint of one connection. The password and the fingerprint are worthless once the session has ended. The addresses stay private.
- The capture is off unless the option is given. The body goes to the given function only: it is never logged and never part of an error.
- The folder must not exist, so no file is overwritten. On Linux the folder is created for the user only (mode 700) and each file with mode 600. On Windows they take the access rules of the parent folder.
- `/captures/` is in `.gitignore`. The fixtures are committed; the captured files never are.

## Done when

- Part 1: tests pass on Windows and Linux for the function receiving the exact bodies, for "not yet" replies not being captured, and for the folder and file handling.
- Part 2: the fixtures and their tests are committed, and the owner has seen the fixtures.
