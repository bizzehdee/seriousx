# T9: Xbox token chain

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out). Design: [Authentication](../docs/authentication.md), first start, steps 6 and 7.
- Requests: 4 and 5 of [the xal-node extract](../research/extracts/xal-node-sign-in-requests.md), checked against the archived `src/msal.ts` (`doXstsAuthentication`, `doXstsAuthorization`) and `src/lib/tokens/xststoken.ts`.

## Scope

In scope:

- The Xbox user token request and the XSTS token request in the `auth` crate, for the relying parties `http://xboxlive.com` (web token) and `http://gssv.xboxlive.com/` (the token that T10 exchanges).
- A parser for the `NotAfter` timestamp of both responses.
- The two Xbox services in `Endpoints` and `Service`.
- The `NOTICE` entry.

Out of scope:

- The streaming token (T10), caching and refresh of tokens (T17), and the handling of HTTP 401 (T18).
- Error details in the body of a failed XSTS response. The reference does not read them, so this task reports the HTTP status only.
- A dependency for dates. The parser is about 40 lines; a date crate would need the owner's approval and would bring far more than this task uses.

## Port, as the reference sends it

Both requests send the headers the reference sends, including `Origin`, `Referer`, and for XSTS `Accept`, `ms-cv` and the reference's browser `User-Agent` string. The source does not show which of them the services require. T12 can test that with the owner; this task does not remove any.

## Units of work

1. **Endpoints by service.** `Endpoints` holds one base URL for each `Service`, and `Service` gains `XboxUserAuth` and `XboxXsts`. Replace `with_microsoft_login` by `with_base_url(service, base_url)`, and the crate-internal `microsoft_login(path)` by `url(service, path)`. One setter serves every service: T10 and T16 add two more, and a method for each would repeat the same two lines five times. The check of a replacement URL does not change. Tests: the existing endpoint tests pass through the new setter; each production base URL is `https`.

2. **Timestamp parser.** Add `crates/auth/src/timestamp.rs` with a crate-internal function that turns `YYYY-MM-DDTHH:MM:SS`, an optional fraction, and `Z` into a `SystemTime`. It accepts years 1970 to 9999 and rejects every other form, including a time zone offset and a date that does not exist. The fraction is dropped. Tests, with expected values from GNU `date`: 1970-01-01T00:00:00Z is 0; 2000-02-29T23:59:59Z is 951868799; 2000-03-01T00:00:00Z is 951868800; 2026-12-10T12:34:56.1234567Z is 1796906096; 2100-03-01T00:00:00Z is 4107542400; 9999-12-31T23:59:59Z is 253402300799. Rejected: 2100-02-29, month 13, hour 24, an offset `+01:00`, no `Z`, a year before 1970, an empty string, and non-ASCII digits.

3. **Xbox tokens.** Add `crates/auth/src/xbox.rs` with `XboxToken` (the token as a `Secret`, the user hash, and the expiry as a `SystemTime`), `RelyingParty` (`Web`, `Gssv`), `AuthClient::request_xbox_user_token(access_token)` and `AuthClient::request_xsts_token(user_token, relying_party)`.
   - A response is rejected when `DisplayClaims.xui` is empty, when the user hash is not 1 to 128 printable ASCII characters without a space, or when `NotAfter` does not parse.
   - The `Debug` output of `XboxToken` shows the expiry only. The user hash identifies the user, so it stays out of logs.
   - Log events, without token or user hash: "Xbox user token issued" and "XSTS token issued" with the relying party.

   Tests in `crates/auth/tests/xbox_tokens.rs`, against a local `wiremock` server, with made-up values:
   - The user token request sends the JSON body of the reference with `RpsTicket` `d=<access token>` and the header `x-xbl-contract-version: 1`, and returns the token, the user hash and the expiry.
   - The XSTS request sends the user token and the relying party, for each relying party, with the headers `x-xbl-contract-version: 1` and `ms-cv: 0`.
   - HTTP 401 gives `UnexpectedStatus` with status 401 and the service.
   - An empty `xui`, a user hash with a control character and a `NotAfter` with an offset are each rejected with the field name.
   - The `Display` and `Debug` text of an error, and the `Debug` text of an `XboxToken`, do not contain the token or the user hash.

4. **NOTICE.** Add the entry for the two requests.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of units 1 to 3 passes, and the T8 tests still pass.
