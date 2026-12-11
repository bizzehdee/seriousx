# B13: On Windows the connection to the console ends a few seconds after each connect

## Spec

[spec-BUG-13](../specs/spec-BUG-13.md)

## Work carried out

1. **Diagnosis.** The owner confirmed that `seriousx` was running on the Linux machine at the same time, and that both machines were in the drop and reconnect loop. With the Linux client closed, the owner ran `seriousx` on Windows alone, and the session stayed connected. The first candidate is confirmed: the two clients took the console from each other. The bug is closed as not a fault of the client, and the learning `.learnings/one-console-one-stream.md` records the behaviour. No code changed.

## Deviations from the spec

- The spec was written after the owner's runs, not before: the first check was a question to the owner, asked before the bug's documents were written.

## Verification

- The owner's report on 2026-12-11: "Stays connected".

## Follow-up

- B14: the reconnect that never gives up, which turned two clients into an endless loop.
