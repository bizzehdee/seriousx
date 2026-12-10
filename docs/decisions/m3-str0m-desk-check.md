# A4 and A5 desk check: `str0m` 0.26.0

Checked on 2026-12-10 by reading the release's source in the `cargo` registry cache. Nothing was compiled and no request was sent to a console. The live check of A4 and A5 is task T45.

Assumptions in [Risks](../risks.md):

- A4: "`str0m` accepts the console's SDP and ICE candidates, and recovers lost packets (NACK and RTX)."
- A5: "`str0m` can set the fixed ID and protocol string of each data channel. Its test suite shows this, but not with a console."

## The crate

| Fact | Value | Evidence |
|---|---|---|
| Latest release | 0.26.0, published 2026-11-22, not yanked | `cargo info str0m`, crates.io API |
| Licence | `MIT OR Apache-2.0`, compatible with `GPL-3.0-or-later` | crate manifest |
| Minimum Rust | 1.89. The workspace uses 1.100. | crate manifest |
| Repository | `algesten/str0m`, not archived, last push 2026-12-09, 55 open issues | GitHub API |
| Maintainers | Five contributors with more than 100 commits each | GitHub API |
| Advisories | None for `str0m` 0.26.0, `str0m-proto` 0.8.0, `str0m-aws-lc-rs` 0.7.0, `is` 0.12.1, `dimpl` 0.9.0, `sctp-proto` 0.10.9, `rcgen` 0.14.12, `time` 0.3.55, `x509-cert` 0.3.1 and `nom` 8.0.0 | [OSV query](../../research/sources/osv-str0m-0.26.0-tree-2026-12-10.json) |
| Unsafe code | Not checked. The workspace lint `unsafe_code = "forbid"` covers the workspace's own crates only. | |

The crate has no `build.rs`. Its default features are `aws-lc-rs` and `examples`; `examples` brings an HTTP server and is not needed.

## Crypto backend

`str0m` needs one crypto backend for DTLS and SRTP. It panics when it is built with none. The count is of package names that are not in `Cargo.lock` today, from `cargo tree` on a scratch project that held the workspace's lock file. A package that is already present at another version is not counted.

| Feature | New packages | Notes |
|---|---|---|
| `aws-lc-rs` | 34 | `aws-lc-rs` 1.19.0 and `aws-lc-sys` 0.47.0 are already in the tree, through `rustls`. Licences of the 34: MIT, Apache-2.0, or a choice of them; `flagset` is Apache-2.0 only. |
| `rust-crypto` | 55 | Pure Rust. Adds a second crypto implementation beside the one `rustls` uses. |
| `openssl` | Not measured | Needs OpenSSL on the build machine, or the `vendored` feature. |
| `wincrypto` | Not measured | Windows only, so Linux would need another backend. |

**Recommendation.** `str0m = "=0.26.0"` with `default-features = false` and the feature `aws-lc-rs`. One crypto implementation then serves both TLS and DTLS, and it already builds on both targets. This needs the owner's approval.

**Approved and measured.** The owner approved this line on 2026-12-10. Adding it changed `Cargo.lock` by 55 entries, with none removed. 37 of them are built on Windows: the 34 above and a second version of `getrandom`, `rand` and `rand_core`. The other 18 belong to features or targets that the build does not use, for example `x509-parser` and its dependencies. The estimate of 34 was given to the owner before the approval; the measured figures are these.

## Data channels (A5)

`ChannelConfig` in `src/sctp/mod.rs` has these fields:

| Field | Meaning in the source |
|---|---|
| `label` | The channel label. |
| `ordered` | Ordered delivery. Default `true`. |
| `reliability` | `Reliable` (default), `MaxPacketLifetime` or `MaxRetransmits`. |
| `negotiated` | `None`: the channel is opened in-band with a DCEP message. `Some(stream_id)`: the channel is declared out-of-band with that stream ID. |
| `protocol` | The protocol string. Default `""`. |

- `SdpApi::add_channel_with_config(config)` adds a channel to an offer. `DirectApi::create_data_channel(config)` adds one without SDP.
- The DCEP open message in `src/sctp/dcep.rs` carries both the label and the protocol string.
- The release's own tests cover both forms: `channel_config_with_protocol` (stream ID 20 with a protocol string) and the in-band tests in `tests/data-channel.rs`.

**Result.** A5 holds at the desk: a chosen stream ID and a protocol string can both be set. The [A6 record](a6-data-channels.md) shows that the reference does not use chosen IDs, so the client needs the in-band form, which `str0m` also has.

## NACK and RTX (A4)

- Video payloads are offered with `nack` feedback by default (`fb_nack: is_video` in `src/format/payload_params.rs`).
- Each default H.264 payload type has an RTX payload type (`resend`) in `src/format/codec_config.rs`. The defaults are profiles `42001f`, `42e01f`, `4d001f` and `64001f`.
- The receive side sends NACK reports (`src/streams/register_nack.rs`) and reads RTX packets (`src/streams/receive.rs`). `set_reordering_size_video` sets how many packets it holds back; the default is 30.
- `Writer::request_keyframe` and `StreamRx::request_keyframe` send PLI or FIR. The reference also asks for a keyframe on the control channel.

**Result.** The release has NACK and RTX for received video. Whether the console sends RTX and answers NACK is unverified.

## What the driver needs from the release

| Need | What the release has |
|---|---|
| One loop that owns the socket and the timers (T35) | `Rtc::poll_output` returns `Transmit`, `Event` or `Timeout`; `Rtc::handle_input` takes `Receive` or `Timeout`. The crate does no input or output itself. |
| The offer (T36) | `Rtc::sdp_api()`, `add_media`, `add_channel_with_config`, `apply`. An offer always has `a=setup:actpass`. |
| The answer and the candidates (T39) | `SdpPendingOffer` with `accept_answer`; `Candidate::from_sdp_string` reads the `candidate:...` form of RFC 5245; `add_local_candidate`, `add_remote_candidate`. |
| One complete H.264 frame (T42) | In frame mode, `Event::MediaData` carries a depacketised frame in Annex B form (`is_avc` is false by default in `src/packet/h264.rs`), a `contiguous` flag, and the RTP time. |

Two points that differ from the plan:

1. `MediaData::network_time` is the arrival time of the **first** packet of the frame. Phase 4 asks for the arrival time of the last packet. The driver knows the time of every `Receive` it passes in, so it can record the time at which the frame was emitted.
2. `Candidate::from_sdp_string` expects `candidate:...`. The reference passes the console's strings to the browser as they are, with an `a=` prefix in its own extra candidates. The form of the console's strings is unverified.

## Unverified

Only a session with a console can show these. They belong to task T45.

- That `str0m` parses the console's SDP answer and completes ICE, DTLS and SCTP with it.
- That the console accepts the offer `str0m` writes. A browser's offer has more header extensions and codecs.
- That the console sends RTX and answers NACK.
- That the data channels open with the labels and protocol strings of the reference.
