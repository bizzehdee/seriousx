# Data

The client has no database. It holds these items.

| Item | Stored in | Notes |
|---|---|---|
| Refresh token | The operating system's credential store, through `keyring-core`. On Windows the credential has "Local" persistence, so it does not roam to other machines. Fallback: a file that only the user can read. | The only token the client stores (R11 in [Constraints](constraints.md)). "Sign out" deletes it. |
| Web token, streaming token, MSAL token | Memory only. | Derived from the refresh token. See [Authentication](authentication.md). |
| Client ID | The user's `seriousx.toml`, key `client_id` in the `[auth]` table. The file is in `%APPDATA%\seriousx\` on Windows, and in `$XDG_CONFIG_HOME/seriousx/` or `~/.config/seriousx/` on Linux. | The repository holds no default value, and the client does not write the file. See risk K1 in [Risks](risks.md). |
| Recorded API responses | Test fixtures in the repository. | All tokens removed before the response is saved. |

A token must never appear in a log, an error message, a test fixture or a commit.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-10 | Changed | The refresh token is stored through `keyring-core`, with "Local" persistence on Windows. |
| 2026-12-10 | Changed | The client ID comes from the user's `seriousx.toml` and has no default in the repository, as the owner decided. |
| 2026-12-10 | Created | The tokens, client ID and recorded responses, and where each is stored. |
