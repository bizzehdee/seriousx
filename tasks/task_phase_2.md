# Phase 2: Sign-in (M1)

## Goal

Implement the device code flow, the token chain, `TokenManager` and `CredentialStore`, as designed in [Authentication](../docs/authentication.md). Provide a command-line tool that signs in and prints the token expiry times, not the tokens. This phase delivers [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out) without its UI, and the first part of the [Command-line tool](../docs/features.md#command-line-tool). Verify assumptions A1 to A3 in [Risks](../docs/risks.md) when the phase starts. The owner must complete the device code sign-in.

## Tasks

- [x] T5: Decision record for the current `xal` release: its version, licence, maintenance state, and the steps of the token chain it covers. This is the desk check for assumption A3. [Spec](../specs/spec-TASK-5.md) [Summary](../summaries/summary-TASK-5.md)
- [x] T6: A token type in `auth` whose value cannot appear in debug output, a log or an error message. [Spec](../specs/spec-TASK-6.md) [Summary](../summaries/summary-TASK-6.md)
- [x] T7: Configuration that supplies the client ID, so that no code path holds it (risk K1). [Spec](../specs/spec-TASK-7.md) [Summary](../summaries/summary-TASK-7.md)
- [x] T8: Device code flow: request a code, report `AuthState::AwaitingUser` with the URL, code and expiry, and poll until the sign-in completes, fails or expires. [Spec](../specs/spec-TASK-8.md) [Summary](../summaries/summary-TASK-8.md)
- [x] T9: Xbox token chain, ported from `xal-node` with its `NOTICE` entry: the user token from the Microsoft access token, then the XSTS token for a relying party, which gives the web token. [Spec](../specs/spec-TASK-9.md) [Summary](../summaries/summary-TASK-9.md)
- [x] T10: Streaming token exchange (XSTS token to xHome streaming token), ported from `xal-node`, with its `NOTICE` entry. [Spec](../specs/spec-TASK-10.md) [Summary](../summaries/summary-TASK-10.md)
- [x] T11: `seriousx` subcommand that signs in and prints the expiry time of each token, and never a token. [Spec](../specs/spec-TASK-11.md) [Summary](../summaries/summary-TASK-11.md)
- [x] T12: Decision records for assumptions A1, A2 and A3, from the owner's first sign-in with the subcommand. Needs the owner. [Spec](../specs/spec-TASK-12.md) [Summary](../summaries/summary-TASK-12.md)
- [ ] T13: Recorded sign-in and token responses with every token removed, as fixtures for the `auth` tests. Needs the owner's sign-in from T12.
- [x] T14: `CredentialStore` trait and its `keyring` implementation: save, load and delete the refresh token. [Spec](../specs/spec-TASK-14.md) [Summary](../summaries/summary-TASK-14.md)
- [x] T15: `CredentialStore` file implementation that only the user can read, used when the system has no credential store. [Spec](../specs/spec-TASK-15.md) [Summary](../summaries/summary-TASK-15.md)
- [x] T16: MSAL token request, ported from `xal-node`, with its `NOTICE` entry. [Spec](../specs/spec-TASK-16.md) [Summary](../summaries/summary-TASK-16.md)
- [x] T17: `TokenManager`: return a valid token for each service, and refresh a token before it expires. [Spec](../specs/spec-TASK-17.md) [Summary](../summaries/summary-TASK-17.md)
- [x] T18: HTTP 401 handling: refresh one time, retry one time, then set `AuthState` to `SignedOut`. [Spec](../specs/spec-TASK-18.md) [Summary](../summaries/summary-TASK-18.md)
- [x] T19: Later start: load the stored refresh token, refresh silently, and report `SignedOut` when the refresh fails. [Spec](../specs/spec-TASK-19.md) [Summary](../summaries/summary-TASK-19.md)
- [x] T20: Sign-out in `auth`: delete the stored refresh token and report `SignedOut`. [Spec](../specs/spec-TASK-20.md) [Summary](../summaries/summary-TASK-20.md)
- [x] T21: Acceptance run: a second run of the subcommand obtains valid tokens with no user action. Needs the owner. [Spec](../specs/spec-TASK-21.md) [Summary](../summaries/summary-TASK-21.md)
- [ ] T103: Decision record for assumption A2: a sign-in with a self-registered client ID, to learn whether it obtains a streaming token. Needs the owner.
- [x] T104: A built-in default for the client ID, which `client_id` in `seriousx.toml` replaces. The configuration file becomes optional. The owner asked for it on 2026-12-10. [Spec](../specs/spec-TASK-104.md) [Summary](../summaries/summary-TASK-104.md)

## Done when

- A second run of the command-line tool obtains valid tokens with no user action.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Added | T104, the built-in default client ID, as the owner asked. It replaces the decision of T7 that the repository holds no default. |
| 2026-12-10 | Added | T103, the test of assumption A2. T12 recorded A2 as untested, and no other task verifies it. |
| 2026-12-10 | Changed | T9 ports the Xbox token requests from `xal-node` and no longer uses `xal`. |
| 2026-12-10 | Added | Tasks T5 to T21 drafted. |
| 2026-12-10 | Created | Goal and done conditions from milestone M1 of the owner's handover. |
