# Phase 12: Optimisation pass (M11)

## Goal

Inspect every part of the project's own code for ways to cut delay, processor and GPU use, and failure, while every feature works as before; and replace crates with code made for this project where that code is smaller, faster or more reliable than a general crate, except security libraries and Rust's standard library. Each change is measured before and after on both target machines. The owner asked for it on 2026-12-11: "low latency and high reliability are the 2 core non-negotiable features of an application like this".

Rules for every task:

- No feature changes; the tests cover what each change touches, and the checks pass on Windows and Linux.
- A change that cuts delay or use is measured before and after with the overlay's figures, T142's log, GPU timestamps or a profiler, and recorded; one that cannot be measured is justified in its record.
- A change that trades delay, reliability or compatibility against another needs the owner's say.
- A crate is replaced only with code made for this project, never with another crate, and never a security library (TLS, DTLS, the credential store, random numbers) or the standard library. The owner approves each replacement.

## Tasks

- [ ] T153: The baseline, recorded in `docs/decisions/`: on both target machines, a live session's delay per stage and its spread, frames per second, processor use of each thread, GPU time per frame, memory, start-up time to the first picture, binary and package sizes; how each is measured, so that every later task measures the same way.
- [ ] T154: The network path: the socket's reading, `str0m`'s handling, the frame assembly and every copy and allocation of a packet and a frame, the socket's buffer sizes, and the thread that reads the socket (B21's finding that a stall of the stream's thread loses packets).
- [ ] T155: Decode and render: the decoders' copies and waits, the upload of pictures from memory, the renderer's passes and the scaling filters' cost, the surface's present mode and frame latency, the waits on the GPU, and the GPU memory kept.
- [ ] T156: The sound path: Opus decoding, the playout buffer's lock and its work in the output's callback, and the buffer's level against the delay it adds.
- [ ] T157: The input path: from a controller's or the keyboard's change to the input packet sent, for each input system, and the thread that carries it; among them the native Linux reader's allocations on each wake (its poll list, its read buffer and its list of readings), found in the review of T149.
- [ ] T158: The window and the UI: egui's work per frame, the repaints, the overlay and the notices, the window thread's events, and what runs on the stream's thread besides the stream.
- [ ] T159: Threads and the system: which work runs on which thread, their priorities, Windows's timer resolution and power settings, waits and polls that could be events, and the hitches of B21.
- [ ] T160: The crates: each crate of T106's review again, under the owner's direction of 2026-12-11 (own code made for this project, not a similar crate, never a security library): what it does for the client, the code that would replace it, its size, and what leaves the lock file. The owner chooses; each chosen replacement becomes its own task.
- [ ] T161: Reliability: every `unwrap`, `expect` and panic path outside tests, every wait without a time limit, every error that is dropped, and the recovery of each failure, against the owner's bar of high reliability.
- [ ] T162: The result, recorded in `docs/decisions/`: the baseline of T153 against the same measures after the pass, on both target machines.

## Done when

- Every task is done or dropped by the owner, each change measured, and T162 shows the result against T153's baseline.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-11 | Changed | T157 names the native Linux reader's allocations on each wake, found in the review of T149. |
| 2026-12-11 | Created | T153 to T162: an optimisation pass over the project's own code and its crates, as the owner asked. |
