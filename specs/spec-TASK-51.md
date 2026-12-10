# T51: `decoder-test-pattern`

## Source

- Phase document: [Phase 5](../tasks/task_phase_5.md).
- [Architecture](../docs/architecture.md#test-pattern-decoder): "It ignores its input and returns moving NV12 frames in system memory. It needs no extra library."

## Scope

In scope:

- `TestPatternDecoder`: for each submitted frame it makes one picture of 1280 by 720 pixels in system memory. The picture is eight colour bars that move to the right from frame to frame.
- `TestPatternBackend`: the backend with the name `test-pattern`. Its probe always succeeds.

Out of scope:

- Showing the pattern (T53). Selecting the backend by name (T55, T56).

## Design

- The bars are the eight colours white, yellow, cyan, green, magenta, red, blue and black, as BT.709 values in limited range. A renderer test can then compare what it shows with known colours.
- The decoder holds at most one picture. A picture that was not fetched is replaced by the next one, so that no queue forms.
- The decoder stamps `decoded_at` with the clock. Tests do not compare that value.

## Done when

- Tests show: the backend's name; a probe gives a decoder; one picture for each submitted frame and none without one; the input bytes do not matter; the picture has the stated size and its first bar is white; the pattern moves and returns to its start after a full turn; the arrival time of the submitted frame is carried over.
- The crate contains no unsafe code.
- The checks pass on Windows and on Linux.

## Checks

The four commands of the workspace, on Windows and in WSL.
