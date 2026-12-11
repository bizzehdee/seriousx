# T132: Decision record for the stream resolution

## Source

- Phase document: [Phase 10](../tasks/task_phase_10.md). The owner asked on 2026-12-11 whether the client can choose the stream's resolution, and, if so, for an option with the highest resolution it accepts (T133).

## Scope

In scope:

- The current source of the reference projects (`xbox-xcloud-player` and `greenlight`): every place that sets a size, a resolution or a system name in the session start, its headers, or the messages to the console.
- What the client sends today, and what the console sent in the recordings of T57 and T63.
- The record `docs/decisions/m9-stream-resolution.md`, with the sources archived.

Out of scope:

- A live run with another value: it needs the console, and comes with T133 if the owner builds it.
- Bitrate limits in the SDP, which the reference leaves commented out.

## Units of work

1. **Record.** Read the sources, archive what is new, write the record. Done when it says which lever exists, which values it takes, what each is known to give, and what is unverified.

## Done when

- The record answers whether the client can ask for a resolution, and the owner has what T133 needs to decide.
