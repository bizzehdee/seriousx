# T23: Console list

## Spec

[spec-TASK-23](../specs/spec-TASK-23.md)

## Work carried out

1. **`auth`.** `Http` (with a new `get`), `Reply` and `checked_base_url` are public. No behaviour changed.
2. **Client.** `SignallingClient` in `crates/signalling/src/client.rs`: the headers of the reference, the address of the default region, and the HTTP 401 rule through `TokenManager::call_with_streaming_token`. The device information is in `device_info.rs`, the text checks in `text.rs`.
3. **Console list.** `SignallingClient::consoles` in `console.rs` returns a `ConsoleList`. A `Console` holds a name, a server ID, a console type and a power state, each checked.
4. **Records.** `NOTICE` entry 7. Dependency rule 6 in [Architecture](../docs/architecture.md).

## Security decisions

- **Address of a request.** Chosen: the path is set on the checked address of the region, so a response cannot change the host. Rejected: joining text as the reference does. The risk avoided is a token sent to another host.
- **Text from the service.** Chosen: reject a list that holds a name with a control character, or an identifier that is not printable ASCII. Rejected: printing what the service sends. The risk avoided is a console name that changes what the terminal shows.
- **Fields.** The client reads four fields of a console and ignores the rest.

## Deviations from the spec

None.

## Verification

| Command | Windows 11 | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | exit 0 | exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0 | exit 0 |
| `cargo build --workspace --all-targets --locked` | exit 0 | exit 0 |
| `cargo test --workspace --locked` | exit 0, 110 tests passed | exit 0, 126 tests passed |

The 16 new tests are in `seriousx-signalling`: 6 unit tests and 10 in `tests/console_list.rs`.

The tests of `signalling` include the test support of `auth` by path (`crates/auth/tests/support/mod.rs`), for the local server that plays the token chain.

Unverified:

- The request against the real service. The owner's acceptance run is T31.
- That the real service sends the four fields with values the checks accept. The only example is the one in the reference's test.
- A request to the address of a region: the tests replace the address, because a region must be `https`. A unit test covers the choice of the address.

## Follow-up

- A second page of the console list is not requested. `ConsoleList::more_available` reports it.
