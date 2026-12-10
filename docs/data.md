# Data

The client has no database. It holds these items.

| Item | Stored in | Notes |
|---|---|---|
| Refresh token | The operating system's credential store, through `keyring`. Fallback: a file that only the user can read. | The only token the client stores (R11 in [Constraints](constraints.md)). "Sign out" deletes it. |
| Web token, streaming token, MSAL token | Memory only. | Derived from the refresh token. See [Authentication](authentication.md). |
| Client ID | Configuration. | Not written into code paths. See risk K1 in [Risks](risks.md). |
| Recorded API responses | Test fixtures in the repository. | All tokens removed before the response is saved. |

A token must never appear in a log, an error message, a test fixture or a commit.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Created | The tokens, client ID and recorded responses, and where each is stored. |
