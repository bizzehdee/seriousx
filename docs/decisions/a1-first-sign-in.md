# A1: the first live sign-in

Run by the owner on 2026-12-10, on Windows, with `seriousx sign-in` at commit `a2dd6a5`. The owner pasted the output of the command. This file holds no token, no sign-in code and no client ID value.

Assumption A1 in [Risks](../risks.md): "The device code flow works with the client ID in use, and its tokens produce a streaming token."

## What was run

- Client ID: the reference value of `xal-node` (`_clientId` in the archived `src/msal.ts`, line 31), in the owner's `seriousx.toml`. The owner decided on 2026-12-10 to use this value for now.
- Account: the owner's Microsoft account. The owner entered the code in a browser.
- The command ran the five steps of the chain in one go: device code and poll, Xbox user token, XSTS token for the web API, XSTS token for the streaming service, xHome streaming token.

## What the output showed

The command printed "Signed in" and an expiry time for each of the five tokens, so each request returned HTTP success and a response that passed the client's checks.

| Step | Observed |
|---|---|
| Device code request | Accepted. The verification address was `https://www.microsoft.com/link`. |
| Poll | Returned tokens after the owner signed in. |
| Xbox user token | Issued. |
| XSTS token, web API | Issued. |
| XSTS token, streaming service | Issued. |
| xHome streaming token | Issued, with three regions, one of them marked as the default. |

Token lifetimes, inferred from the printed expiry times. The command prints no issue time, so each value assumes that the token was issued within a few seconds of the others:

| Token | Lifetime |
|---|---|
| Device code | About 15 minutes |
| Microsoft access token | About 1 hour |
| Xbox user token | About 4 days |
| XSTS token, web API | About 16 hours |
| XSTS token, streaming service | About 16 hours |
| xHome streaming token | About 4 hours |

The name of the default region is left out of this file. It shows roughly where the owner is, and the repository is public.

## What this settles

Each item was listed as unverified in the summary of its task.

- The client's requests are accepted by the real services as written (T8 to T10).
- The `NotAfter` timestamps have the form the parser accepts: a different form would have stopped the command with an error (T9).
- The streaming token response has the fields the client reads, and marks a default region (T10).

## What this does not settle

- **Which headers the Xbox services require.** The requests sent every header of the reference, including the browser `User-Agent`, `Origin` and `Referer`. No request was sent without them.
- **The HTTP status of a pending poll.** The client expects HTTP 400 with `authorization_pending`. The run succeeded, which fits that. If the owner signed in before the first poll, no pending answer was received at all; the output cannot tell.
- **Refresh.** No refresh token was used. T19 covers that.
- **Linux.** The run was on Windows.
- **Other accounts.** One account was used. No other kind of account was tested, such as one without an Xbox profile.

## Results

| Assumption | Result |
|---|---|
| A1 | **Holds**, with the reference client ID. The device code flow works, and its tokens produce an xHome streaming token. The fallback (redirect flow) is not needed. |
| A2 | **Not tested.** No sign-in was made with a self-registered client ID. The client depends on the reference client ID until someone tests one, so risk K1 stays open. |
| A3 | No longer applies. The client does not use `xal`. See [the A3 desk check](a3-xal-desk-check.md). The live run used the client's own code for every step. |
