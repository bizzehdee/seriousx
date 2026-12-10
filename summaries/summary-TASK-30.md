# T30: Decision record for assumption A9

## Spec

[spec-TASK-30](../specs/spec-TASK-30.md)

## Work carried out

1. **Decision record.** [A9: waking a console from Sleep](../docs/decisions/a9-wake-from-sleep.md).
2. **Risks.** The note for A9 in [Risks](../docs/risks.md).

## Result

A9 holds for a console in Sleep. The console list gave `ConnectedStandby` before the session and `On` after it, and the session was ready 8.3 seconds after the start request. The owner states that the console was off, in Sleep, and saw no visible sign of it turning on.

## Deviations from the spec

None.

## Verification

No code changed, so no test was run for this task. The evidence is the owner's output and statement.

Unverified:

- A console set to "Shutdown (energy saving)".
- The share of the 8.3 seconds that is the wake.
- The power option on the console, which was not read from the console.

## Follow-up

- The `session` subcommand leaves a console that was asleep powered on. The owner may want it to say so.
