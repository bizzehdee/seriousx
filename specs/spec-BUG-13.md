# B13: On Windows the connection to the console ends a few seconds after each connect

## Source

- Bug: B13 in [Bugs](../tasks/bugs.md).

## Scope

In scope:

- Diagnosis by elimination, with the candidates in the bug entry. The first to test is a second client streaming from the same console, as the owner's Linux machine may still run `seriousx`.
- A learning in `.learnings/` if the cause is not a fault of the client.

Out of scope:

- Changes to reconnect, which are B14.

## Units of work

1. **Diagnosis.** The owner closes any other client and runs `seriousx` on Windows alone. Done when the result confirms or rules out the first candidate.

## Done when

- The bug entry names the confirmed cause, or the candidates left.
