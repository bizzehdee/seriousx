# T8: Device code flow

## Spec

[spec-TASK-8](../specs/spec-TASK-8.md)

## Work carried out

1. **Dependencies.** `Cargo.toml` pins `reqwest` 0.13.5 (features `rustls`, `json`, `form`; no default features), `tokio` 1.54.1 (no default features), `tracing` 0.1.44 and `wiremock` 0.6.5. OSV listed no advisory for any of the four on 2026-12-10. `Cargo.lock` now lists 201 packages.
2. **Endpoints.** `crates/auth/src/endpoints.rs`: `Endpoints` and `InvalidEndpoint`. Three tests.
3. **HTTP exchange and errors.** `crates/auth/src/http.rs` and `crates/auth/src/error.rs`: `AuthError`, `Service`, and the shared exchange with its timeouts, no redirects and the 1 MiB body limit. Two tests.
4. **`AuthState`.** `crates/auth/src/state.rs`.
5. **Device code request and poll.** `crates/auth/src/client.rs` (`AuthClient`) and `crates/auth/src/device_code.rs` (`DeviceCode`, `MicrosoftTokens`, `request_device_code`, `poll_device_code`). Seven tests in `crates/auth/tests/device_code.rs`.
6. **NOTICE.** Entry 1 names `xal-node`, MIT, `src/msal.ts`.

Also changed: `docs/authentication.md` states the polling rule; `research/index.md` lists the archived Microsoft Learn excerpt.

## Deviations from the spec

- The poll also treats the error code `access_denied` as a declined sign-in. RFC 8628 uses that code; the Microsoft page uses `authorization_declined`. The spec named only the second.
- A rejected error code that is not shaped like an OAuth error code is reported as `unrecognised`. The spec did not say what the client reports in that case.
- Unit 2 has one test the spec did not list (a path is joined to the base URL), and the rejection test also covers an `ftp` URL.
- The "no response body in an error" test covers a third case: valid JSON with a field of the wrong type.

## Verification

Run on Windows with cargo 1.100.1:

| Command | Observed result |
|---|---|
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 |
| `cargo test --workspace --locked` | exit 0, 27 tests passed (8 in `seriousx-app`, 12 unit tests and 7 integration tests in `seriousx-auth`) |

Every test request goes to a `wiremock` server on a loopback address. The tests use made-up values.

Unverified:

- The flow against Microsoft. No request has been sent to `login.microsoftonline.com`. Task T12 does that with the owner.
- The build on Linux. The automated build has not run. The `rustls` feature of `reqwest` builds `aws-lc-rs`, which needs a C compiler and CMake or prebuilt bindings on the build machine.
- The HTTP status of the polling errors. The code expects HTTP 400, from RFC 8628 and RFC 6749. The Microsoft page does not state the status.

## Follow-up

- T11 passes the Tokio sleep function to `poll_device_code`.
