# M11: The sound path

T156 looked for time to gain on the sound path, measured on the Linux target machine as the owner decided on 2026-12-12. One change was kept: on Linux the output asks the device for 256-frame periods, which halved the device's predicted latency, from 32 to 16 ms, with no underrun added. The processor's share of the path is too small to gain from: decoding, the lock and the output's callback are left with their figures below.

## How the path runs

`Sound::play` decodes each Opus packet with `opus-pure` on the draw thread and pushes the samples to the playout (`crates/app/src/play.rs`). The playout is one `Mutex<Playout>`, which the draw thread locks for each push and cpal's output callback locks for each device buffer. Inside the lock, the callback makes each frame by interpolation, holding the level at 40 ms (`START_LEVEL`) by moving its rate by up to 0.5 % (`crates/audio/src/playout.rs`). The device's own buffer comes after the playout.

## What is measured

`seriousx play --measure` gives, since T156 (`crates/audio/src/sound_measure.rs`):

- **Decoding a packet**: `opus-pure`'s decode of each packet, with the filling of any gap before it, in steps of 1 µs.
- **The waits for the lock**: of each push, and of each call of the output's callback, in steps of 1 µs.
- **The output's work**: each call from taking the lock to its end, noted at the next call so that a call takes the lock once.
- **The device's buffer**: the time of the frames each call is asked for.
- **The output's latency**: from each call to the playing of its first sample, as cpal predicts it from the system's delay report (`OutputStreamTimestamp`). It is not measured at the speaker.
- **The sound waiting to play while it plays**: the playout's level as each call begins, while it plays; its lowest, 1st and 5th percentiles and median, in steps of 0.1 ms.
- **Underruns, drops and catch-ups**: the playout's own counts. A device's own underrun, an ALSA xrun, is not in them: cpal reports it to the stream's error callback, which logs "audio output error".

The figures are kept beside the playout, under its lock, so the callback takes no other lock, and each `Spread` is made when the output opens, so the callback allocates nothing for them.

## Linux target machine

Release builds on the machine of the baseline, 2026-12-12, each a session with moving video and sound, `seriousx --verbose play --measure --scaling-filter bilinear`, the default decoder.

| Run | Commit | Device period | Length | Frames after a gap |
|---|---|---|---|---|
| L | ed1be95 | system default | 633.5 s | 1 |
| M | e3b2835 | 256 frames | 565.0 s | 0 |

| Sound, µs: median / 95th / 99th / maximum | L | M |
|---|---|---|
| Decoding a packet | 50 / 64 / 73 / 158 | 47 / 61 / 69 / 106 |
| A push waiting for the lock | 1 / 1 / 1 / 13 | 1 / 1 / 1 / 9 |
| The output waiting for the lock | 1 / 1 / 1 / 27 | 1 / 1 / 1 / 28 |
| The output's work | 5 / 5 / 6 / 37 | 3 / 3 / 3 / 48 |

| Sound output | L | M |
|---|---|---|
| The device's buffer | 10.67 ms | 5.33 ms |
| The output's latency, median / maximum | 31.95 / 32.00 ms | 15.95 / 16.00 ms |
| Sound waiting while it plays: lowest / 1st / 5th / median | see below | 1.60 / 29.30 / 29.60 / 40.10 ms |
| Underruns / dropped / catch-ups | 2 / 280 ms / 1 | 1 / 0 ms / 0 |
| `cpal_alsa_out`, share of a core | 0.2% | 0.4% |

The packets are 20 ms each: 31,668 decoded in run L's 633.5 s. Run L's level counted the calls before the first sound too, when the output was open and the session still connecting: about 1% of its calls saw an empty buffer, so its low end read 0.10 ms, which is not the sound running dry. f8d3861 counts the level only while the playout plays; run M is the first with it. Run L's underruns and its catch-up came in a run whose video also had a gap in the stream. The owner saw no "audio output error" in run M.

The frame figures of both runs match T155's final run, K, at the median and the 95th and 99th percentiles: decode 0.15 / 0.15 / 0.20 ms, present 0.25 / 0.25 / 0.30, GPU after the last packet 2.80 / 3.43 to 3.45 / 6.45 to 6.51. Processor 7% of one core in all three; resident memory 104 to 106 MB.

## The areas

- **Opus decoding.** Left: 47 to 50 µs a 20 ms packet at the median, about 0.25% of a core, on a draw thread that is idle most of a frame with the default decoder. With FFmpeg the draw thread hands frames to the decode thread (T155), so it is free for the sound there too.
- **The playout's lock.** Left: a push and a call of the callback each wait 1 µs at the 99th percentile and 28 µs at most. A lock-free ring would remove waits that are already too short to see.
- **The output's callback.** Left: 3 to 5 µs of work a call at the median, for a buffer of 5.33 or 10.67 ms.
- **The device's buffer.** Kept, e3b2835, by the owner's decision on 2026-12-12. With the system's default, PipeWire's ALSA plugin chose 512-frame periods and cpal predicted 32 ms from a call to its playing, as much again as the playout's 40 ms. On Linux the output now asks for 256-frame periods, which cpal's ALSA backend pairs with a buffer of two periods (`BufferSize::Fixed`); a device that refuses them, or a stream that will not start with them, gets the system's default. Run M: the predicted latency fell to 16 ms, with one playout underrun against L's two, nothing dropped, no catch-up, and no xrun; the output thread's share of a core rose from 0.2% to 0.4%, for twice as many calls. Windows keeps the system's default until it is measured there.
- **The playout's level.** Left: the 40 ms that the sound is held behind the picture is a documented feature, out of the spec's scope. Run M's figures are for the owner's decision: while playing, the level fell below 29.3 ms in 1% of calls and to 1.6 ms at its lowest, in the run's one underrun.

## Result

On Linux the sound now reaches the device about 16 ms sooner: the playout's 40 ms and a predicted 16 ms from the output, against 40 and 32 before. Decoding, the lock and the callback cost too little to change. The rest of the client's figures are as in T155's final run. Windows is to come, with the baseline's run there.
