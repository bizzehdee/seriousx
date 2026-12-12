# A frame's arrival time is when the client reads it, not when it arrives

Established: 2026-12-12, at b791979 (T155).

`EncodedVideoFrame::received_at`, which every delay figure starts from (the overlay, `--measure`'s decode and "after its last packet"), is noted when the client reads the frame's last packet from the socket (`crates/transport/src/webrtc.rs`). A packet that waits in the socket, because the thread that reads it is busy, waits before that instant, so no figure counts the wait. `--measure`'s socket lines bound it ("Unread between two reads") but do not give it per frame.

So a change that moves work off the thread that reads the socket moves that wait into the figures: the work no longer hides it. With FFmpeg decoding on its own thread (run G of [the T155 record](../docs/decisions/m11-decode-render.md)), the socket's unread share fell from 43.6% to 0.3%, and the decode's 99th percentile rose from 12.45 to 19.10 ms, because frames that arrive close together now wait for the decoder after they are read instead of before.

Compare such a change on the median and the 95th percentile, where frames seldom wait, and read its tails against the socket's figures. The kernel's arrival timestamp for each packet (`SO_TIMESTAMPNS` on Linux) would give the true delay; the client does not take it (the owner's decision in T154).
