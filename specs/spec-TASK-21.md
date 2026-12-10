# T21: Acceptance run

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md), task T21 and the phase's "Done when".
- Feature: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out): "Later starts refresh silently."

## Scope

In scope:

- A record of the owner's two runs of `seriousx sign-in` on Windows: what they show, and what they do not.
- A check of the stored credential's name and persistence. The check reads no secret.

Out of scope:

- A run on Linux. Sign-out with a stored sign-in. The MSAL token request.

## Units of work

1. **Record.** The owner runs `seriousx sign-in` twice. The summary records the observations, without the sign-in code, the region name or any token.
2. **Stored credential.** List the credential with `cmdkey /list` and record its target name and its persistence.

## Done when

- The second run printed token expiry times and asked for no code.
- The summary names what the runs verified and what stays unverified.
