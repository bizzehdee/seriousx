# T10: Streaming token exchange

## Source

- Phase document: [Phase 2](../tasks/task_phase_2.md).
- Features served: [Sign-in and sign-out](../docs/features.md#sign-in-and-sign-out). Design: [Authentication](../docs/authentication.md), the streaming token (xHome).
- Request: 6 of [the xal-node extract](../research/extracts/xal-node-sign-in-requests.md), checked against the archived `src/msal.ts` (`getStreamToken`) and `src/lib/tokens/streamingtoken.ts`.

## Scope

In scope:

- The exchange of the XSTS token for the `gssv` relying party into an xHome streaming token, in the `auth` crate.
- The parts of the response that later phases use: the token, its lifetime, and each region's name, base address and default flag.
- The xHome service in `Endpoints` and `Service`, and the `NOTICE` entry.

Out of scope:

- The xCloud offerings (`xgpuweb`, `xgpuwebf2p`). The project streams from the user's own console only.
- The other response fields (`market`, `tokenType`, `networkTestHostname`, `fallbackPriority`, `clientCloudSettings`). No current task reads them.
- Any request to a region's base address (phase 3), and caching or refresh (T17).

## Units of work

1. **Service.** `Service` gains `XhomeStreaming`, and `Endpoints` its production base URL `https://xhome.gssv-play-prod.xboxlive.com`. The test "every production base URL is https" covers it.

2. **Streaming token.** Add `crates/auth/src/streaming.rs` with `StreamingToken` (the token as a `Secret`, the lifetime, the regions), `Region` (name, base address, default flag), `StreamingToken::default_region()` and `AuthClient::request_streaming_token(gssv_token)`.
   - The request sends the JSON body `{ "token": <XSTS token>, "offeringId": "xhome" }` and the headers `Cache-Control: no-store, must-revalidate, no-cache` and `x-gssv-client: XboxComBrowser`, as the reference does.
   - A response is rejected when `durationInSeconds` is 0, when there is no region, when a region name is not 1 to 64 printable ASCII characters, or when a region's `baseUri` is not an `https` URL. Later requests send the streaming token to that address, so plain `http` is refused.
   - `default_region()` returns the first region whose default flag is set, as the reference does, or nothing.
   - Log event, without the token: "streaming token issued", with the lifetime and the number of regions.

   Tests in `crates/auth/tests/streaming_token.rs`, against a local `wiremock` server, with made-up values:
   - The request sends the body and the `x-gssv-client` header, and returns the token, the lifetime, both regions and the default region.
   - No region flagged as default gives no default region.
   - `durationInSeconds` of 0, an empty region list, a region name with a control character and an `http` base address are each rejected with the field name.
   - HTTP 403 gives `UnexpectedStatus` with status 403 and the service.
   - The `Display` and `Debug` text of an error, and the `Debug` text of a `StreamingToken`, do not contain a token.

3. **NOTICE.** Add the entry.

## Done when

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --workspace --all-targets --locked` and `cargo test --workspace --locked` each exit 0 on Windows.
- Every test of unit 2 passes, and the earlier tests still pass.
