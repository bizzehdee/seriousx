# T21: Acceptance run

## Spec

[spec-TASK-21](../specs/spec-TASK-21.md)

## Work carried out

1. **Record.** The owner ran `seriousx sign-in` twice on 2026-12-10 on Windows 11, at commit `97612a8`, with the reference client ID.
2. **Stored credential.** Listed with `cmdkey /list`.

## Observations

| Run | Observed |
|---|---|
| First | Asked for a device code. After the sign-in it printed "The sign-in is stored in the credential store of the system", the two expiry times and three regions with a default. |
| Second, seconds later | Printed "Signed in with the stored sign-in. No code is needed.", the two expiry times and three regions. It asked for nothing. |

- The web token of the second run expires 7 seconds later than that of the first run. Its lifetime is fixed, so the second run received new tokens and did not reuse those of the first. This is the first time the refresh request ran against Microsoft, and it works with the reference client ID.
- The Xbox user token, both XSTS tokens and the streaming token were issued again from the refreshed access token.
- Lifetimes, as in the first live sign-in: web token 16 hours, streaming token 4 hours.
- Credential Manager holds one generic credential with the target `microsoft-refresh-token.seriousx` and "Local machine persistence". The real refresh token therefore fits in the 2,560 bytes that Windows accepts.

The phase's "Done when" holds on Windows: a second run obtained valid tokens with no user action.

## Deviations from the spec

None.

## Corrections to earlier records

Earlier checks in this phase ran `cmdkey /list` from Git Bash, which rewrites `/list` to a file path. `cmdkey` then prints "The command line parameters are incorrect" and lists nothing, so a count of zero proved nothing. Two summaries relied on it:

- [T14](summary-TASK-14.md): "no test credential left" was not verified.
- [T20](summary-TASK-20.md): "held no SeriousX credential before or after" was not verified.

With the conversion off (`MSYS_NO_PATHCONV=1`), the list showed four test credentials named `seriousx-test-<process ID>-persistence`, each holding the made-up test value. They were deleted by name on 2026-12-10, and the list was checked again: none left, and the real credential still present. They are evidence for bug B1, which is updated.

## Unverified

- The same two runs on Linux.
- Whether Microsoft returns a different refresh token on each refresh. The check would have to read the stored token.
- A start after the access token and the Xbox tokens have expired on their own. The second run was seconds after the first.
- `seriousx sign-out` with a stored sign-in.
- The MSAL token request, and the handling of HTTP 401 against a real service.

## Follow-up

- B1, with new evidence.
