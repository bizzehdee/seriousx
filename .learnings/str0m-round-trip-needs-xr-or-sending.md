# str0m gives a round trip only for sent media or from an XR report

Established: 2026-12-20, from the source of `str0m` 0.26.0, while building the poor connection warning (#216).

- `PeerStats::rtt` comes from the TWCC register of the media the client sends (`twcc_tx_register.rtt()` in `src/session.rs`). The client sends no media, so it stays `None`. `PeerStats::ingress_loss_fraction` needs TWCC on the received media.
- `MediaIngressStats::rtt` for the received video comes only from an RTCP XR DLRR block (`src/streams/receive.rs`). The console must send one in answer to the client's XR, and whether it does is unverified.
- `MediaIngressStats::loss` is the fraction lost in the last receiver report that `str0m` sent for the stream. It is computed from the packets received, so it is always there once reports flow.
- The statistics come only when `RtcConfig::set_stats_interval` is set; they are off by default.
- So the warning takes the loss from `MediaIngressStats::loss`, and the round trip only when it is known. The log's `round_trip_ms` shows whether the console's reports give one.
