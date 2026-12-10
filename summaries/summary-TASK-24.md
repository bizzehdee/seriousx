# T24: Session start

## Spec

[spec-TASK-24](../specs/spec-TASK-24.md)

## Work carried out

1. **Client.** `Request::Post` in `crates/signalling/src/client.rs`. The content type is set before the body, which gives one content type header.
2. **Session path.** `SessionPath` in `session_path.rs`.
3. **Session start.** `SignallingClient::start_session` in `session.rs` returns a `Session`.
4. **Records.** `NOTICE` entry 8. Learning: [`reqwest` appends a header](../.learnings/reqwest-header-appends.md).

The test support gained a console fixture, and `mount_unauthorized` now names the path, so that it cannot answer a request of the token chain.

## Security decisions

- **Session path.** Chosen: accept only segments of letters, digits, `-` and `_`. Rejected: using the path as the service sends it, as the reference does. The risk avoided is a response that directs a request with the streaming token to another path form, such as one with `..` or a host.

## Deviations from the spec

- `Session::path` is public. The spec did not name it. It lets a test observe the kept path.

## Verification

| Command | Windows 11 | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | exit 0 | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 | exit 0 |
| `cargo test --workspace --locked` | exit 0, 118 tests passed | exit 0, 134 tests passed |

The 8 new tests: 3 unit tests of the path check and 5 in `tests/session_start.rs`.

Unverified:

- The request against the real service, and the status and body the service answers with.
- Whether the service needs each setting of the body. The values are the reference's.

## Follow-up

- The locale is the constant `en-US`. The reference has an option for it.
