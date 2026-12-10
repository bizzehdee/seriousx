# T36: SDP offer

## Spec

[spec-TASK-36](../specs/spec-TASK-36.md)

## Work carried out

1. **Dependency.** `str0m = "=0.26.0"` in the workspace, with default features off and the feature `aws-lc-rs`, as the owner approved on 2026-12-10. `crates/transport` uses it.
2. **Configuration.** `rtc_config` in `crates/transport/src/offer.rs`: H.264 and Opus, and no other codec.
3. **Offer.** `write_offer`: audio `sendrecv`, video `recvonly`, and the four data channels opened in-band.
4. **Channel values.** `crates/transport/src/channel_spec.rs`: the label and the protocol string of each channel.
5. **Attribution.** `NOTICE` entry 16.
6. **Records.** [The `str0m` desk check](../docs/decisions/m3-str0m-desk-check.md) has the measured size of the dependency. [Stack](../docs/stack.md) names the pin.

## The dependency, as measured

The owner was told "34 new packages" before the approval. The measured change to `Cargo.lock` is 55 new entries and none removed. 37 are built on Windows: the 34, and a second version of `getrandom`, `rand` and `rand_core`. The other 18 belong to features or targets that the build does not use.

## Deviations from the spec

- T36 is in one commit with T35, T39 and T42. The offer alone is unused code, and the workspace builds with warnings as errors.

## Verification

| Check | Windows | Linux (WSL Ubuntu 24.04) |
|---|---|---|
| `cargo fmt --all --check` | pass | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | pass |
| `cargo build --workspace --all-targets --locked` | pass | pass |
| `cargo test --workspace --locked` | 202 passed, 0 failed | 218 passed, 0 failed |

Six unit tests are new for this task: four read the offer text, two check the channel values. The loopback test of T35 shows that a second `str0m` peer accepts the offer and sees the four channels with their protocol strings.

Unverified: that a console accepts the offer. A browser's offer has more codecs and header extensions. This is task T45.
