# T65: Decision record for the Opus decoder and `cpal`

## Source

- Phase document: [Phase 6](../tasks/task_phase_6.md).
- [Stack](../docs/stack.md): audio with `opus` and `cpal`.
- The console's audio, from the recorded SDP answer: Opus, 48 kHz, two channels, `minptime=10;useinbandfec=1`.

## Scope

In scope:

- The current releases of `opus`, of the pure-Rust Opus decoders, and of `cpal`: version, licence, maintenance, advisories, the size of the tree in a copy of the workspace, and the native libraries and tools each needs to build on Windows and on Linux.
- Whether each decoder conceals a lost packet and uses in-band FEC.
- What the two development machines have of those tools.

Out of scope:

- Adding a crate. The owner approves first. Installing a tool on a machine.

## Done when

- The record exists, and every statement in it names its evidence or is marked unverified.
- The advisory query is archived and indexed in `research/`.
