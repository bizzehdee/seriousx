# T49: Error types in `core`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#core-interfaces), rule 5: "A decoder error must report whether a new keyframe is required." And [Recovery during a stream](../docs/architecture.md#recovery-during-a-stream).

## Scope

In scope:

- `DecodeError`, with two kinds: the decoder works again from the next keyframe, or the decoder cannot go on. `keyframe_required` tells them apart.
- `RenderError`, with two kinds: the renderer was given a frame in GPU memory that it does not take, or it failed.
- `Unsupported`: the reason why a backend cannot work on this machine, for the log.

Out of scope:

- The traits that return these errors (T50). What `pipeline` does with them (T55, T61).

## Design

The texts in the errors come from a backend. A backend puts no token and no network address in them: it sees neither.

## Done when

- The three types exist in `core`, one in each file, and `core` exports them.
- Tests show: only the keyframe kind of `DecodeError` reports that a keyframe is required; each error's text names its reason.
- The checks pass on Windows and on Linux.

## Checks

The four commands of the workspace, on Windows and in WSL.
