# T26: MSAL token delivery

## Spec

[spec-TASK-26](../specs/spec-TASK-26.md)

## Work carried out

1. **`auth`.** `Reply::require_success`; `success_json` uses it.
2. **Delivery.** `send_msal_token` in `crates/signalling/src/connect.rs`: an MSAL token from `TokenManager::msal_token`, sent with the "connect" request.
3. **Wait.** `wait_until_ready` sends the token the first time it sees `ReadyToConnect`, and continues to wait.
4. **Records.** `NOTICE` entry 11.

## Deviations from the spec

None.

## Verification

| Command | Windows 11 | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | exit 0 | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 | exit 0 |
| `cargo test --workspace --locked` | exit 0, 139 tests passed | exit 0, 155 tests passed |

The 7 new tests are in `tests/msal_delivery.rs`.

Unverified:

- The "connect" request against the real service, and the status it answers with. The client accepts any 2xx status and reads no body.
- The MSAL token request against the real service. No live run has used it yet.
- Whether a real session asks for the token a second time.
