# The sound's reserve is thinner than its level

Established: 2026-12-27.

The playout holds its level, as it is before each call of the output, at 40 ms in the mean. On a phone with Android 12 AAudio asked for blocks of up to 20 ms, sometimes ahead of time, and the console sends packets of 20 ms. After a block that waits for its packet only 10 to 20 ms are left. So the sound ran dry with packets 20 to 33 ms apart, no loss, and a handover within 0.4 ms (#276).

To see why the sound ran dry, read the lines "the sound ran dry" in the log with `--verbose`: `packet_gap_ms` is the time between the two packets around it, and `asked_ms` what the system took in the 100 ms before. A `packet_gap_ms` near 20 does not mean that the packets came in time: those before it may have been late.

A fix has to look at what is left after a call, as `crates/audio/src/reserve.rs` does, and not at the mean level.
