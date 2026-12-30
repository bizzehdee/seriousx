# Authentication

The user signs in one time with the Microsoft account that is signed in on the console. The client uses the device code flow, so it needs no embedded browser and never sees the password.

## First start

1. The client finds no stored refresh token. It shows the sign-in screen.
2. The client requests a device code from Microsoft.
3. The client shows a URL and a short code. A QR code of the URL is optional.
4. The user opens the URL on any device, enters the code and signs in.
5. The client polls Microsoft until the sign-in completes. It waits the interval that Microsoft names between polls, and stops when the user declines or the code expires. It receives an access token and a refresh token.
6. The client runs the Xbox token chain.
7. The client saves the refresh token in the credential store.
8. The client shows the console list.

## Later starts

1. The client loads the refresh token.
2. The client refreshes silently and runs the token chain.
3. The client shows the console list.

If Microsoft rejects the refresh, the client deletes the stored refresh token and shows the sign-in screen again. If the refresh fails for another reason, such as no network, the client reports `SignedOut` and keeps the stored refresh token, and the next start tries it again.

## Tokens the client needs

| Token | Purpose | When to request |
|---|---|---|
| Web token | Calls to the Xbox web APIs. The console list does not use it: see [Protocol](protocol.md). | After sign-in. |
| Streaming token (xHome) | Access to the streaming API. | After sign-in. |
| Streaming token (Xbox Cloud Gaming) | Access to the streaming API of the cloud. An account without cloud gaming is refused it, and keeps its sign-in and its consoles. A cloud token that is rejected twice with HTTP 401 is forgotten alone: rule 3 is for the other services. | When the cloud is first used. |
| MSAL token | Sent to the streaming service to log in on the console. It expires within 15 minutes. | Immediately before each session start. |

The token names come from [`xal-node`](https://unknownskl.github.io/xal-node/docs/api), the TypeScript library that Greenlight uses. The client sends every request of the chain itself. Port each request from `xal-node`. The requests are listed in [the extract](../research/extracts/xal-node-sign-in-requests.md).

## Structure of the `auth` crate

| Part | Responsibility |
|---|---|
| `AuthState` | `SignedOut`, `AwaitingUser { url, code, expires_at }`, `SignedIn`, `Failed`. The UI displays this state and nothing more. |
| `TokenManager` | Returns a valid token for each service. Refreshes a token before it expires. |
| `CredentialStore` trait | Saves, loads and deletes the refresh token. |

`CredentialStore` has two implementations: `KeyringStore` (the operating system's credential store, through `keyring-core`; on Android, the Android Keystore) as the default, and `FileStore` as the fallback on Linux, where some systems have no Secret Service.

`FileStore` keeps the refresh token in a file that is not encrypted. Its protection is the permission bits: the file has mode 0600 and its directory 0700, and the store refuses a file or a directory that other users can use, a symbolic link in place of either, and a file whose owner differs from the directory's. The client uses it only when the system reports that it has no credential store, and it tells the user. When the credential store is available, the client deletes a token file left from an earlier run. A credential store that exists and fails is not replaced by the file.

## Rules

1. Store only the refresh token. Derive every other token from it.
2. Never write a token to a log, an error message or a test fixture. The capture of replies for fixtures (`AuthClient::with_reply_capture`) is handed each body with every string replaced by a placeholder of the same shape, except in a short list of fields that hold no secret, so no token leaves the crate through it.
3. On an HTTP 401 response, refresh one time and retry one time. If that fails, set `AuthState` to `SignedOut`. The client then deletes the stored refresh token: a sign-in that the services have rejected does not stay stored. A caller passes its request to `TokenManager`, which applies this rule; the caller does not handle HTTP 401 itself.
4. "Sign out" deletes the stored refresh token and drops every token in memory. It does not revoke the refresh token at Microsoft: the reference has no such request.
5. With several accounts ([#286](https://github.com/bizzehdee/seriousx/issues/286)), each has an entry of its own in the credential store. The first is `microsoft-refresh-token`, as when there was only one, so nothing is moved from an earlier version; another adds a random ID to that name, as the fallback file does. One `TokenManager` serves one account. At a switch it leaves: it drops its tokens under their lock, so that a task that still holds it can neither ask for a token nor save one. The claims of the web token name the account, by which a new sign-in is known to be for one that is there already.
6. In the snap ([#297](https://github.com/bizzehdee/seriousx/issues/297)), the keyring is closed to the client. The desktop's Secret portal gives the snap a secret of its own, from which a key is made (HKDF with SHA-256). With it each sign-in is encrypted in a file, `sealed-refresh-token`, by AES-256-GCM with a new nonce at each save; the name of the file, and so the account, is bound to it. A file that cannot be read leads to a new sign-in. Only a desktop without the portal leads to the file that is not encrypted, and the sign-in in it is moved as soon as there is a portal. A portal that fails, for example as the user leaves the keyring locked, is an error, and no weaker file is used.

A poll for the code that does not complete does not end the sign-in: the client asks again until the code expires, and after a timeout waits twice as long (RFC 8628, section 3.5). On Android the browser covers the client while the user enters the code, and an app that is not on the screen reaches no network then ([#287](https://github.com/bizzehdee/seriousx/issues/287)).

## Console settings the user must enable

- "Enable remote features" must be on.
- The power mode must be "Sleep". Otherwise the client cannot wake the console.

## Open questions

None. The unverified assumptions about sign-in (A1 to A3) are in [Risks](risks.md).

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-30 | Added | The encrypted sign-in of the snap (#297). |
| 2026-12-28 | Added | The sign-ins of several accounts (#286). |
| 2026-12-28 | Changed | A poll that does not complete no longer ends the sign-in (#287). |
| 2026-12-27 | Changed | The credential store on Android (#267). |
| 2026-12-26 | Added | The streaming token of Xbox Cloud Gaming, and what a rejected one leaves in place (#234). |
| 2026-12-12 | Changed | Rule 2 names the redacted capture of replies for fixtures (#13). |
| 2026-12-10 | Changed | The web token is not used for the console list. |
| 2026-12-10 | Changed | The fallback store is `FileStore`: its protection, when the client uses it, and what happens to a left token file. |
| 2026-12-10 | Changed | Rule 4 names the tokens in memory, and that the refresh token is not revoked at Microsoft. |
| 2026-12-10 | Changed | The later start names what happens to the stored refresh token after a rejected refresh and after another failure. Rule 3 no longer says that `SignedOut` means an empty store. |
| 2026-12-10 | Changed | Rule 3 names what happens to the stored refresh token after a second HTTP 401, and that `TokenManager` applies the rule for its callers. |
| 2026-12-10 | Changed | The default `CredentialStore` is named `KeyringStore` and uses `keyring-core`. |
| 2026-12-10 | Changed | Polling follows the interval and the stop conditions that Microsoft documents, not the one-second retry of the reference. |
| 2026-12-10 | Changed | The client ports every request of the chain from `xal-node` and does not use `xal`. |
| 2026-12-10 | Created | Sign-in flow, tokens, `auth` crate structure and rules from the owner's handover. |
