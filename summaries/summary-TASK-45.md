# T45: Decision records for A4, A5 and A10 against the console

## Spec

[spec-TASK-45](../specs/spec-TASK-45.md)

## Work carried out

1. **Connection.** [The record for A4, A5 and A6](../docs/decisions/a4-a5-console-connection.md): what the owner's first run of `seriousx record` shows, step by step, and what it does not settle.
2. **Data rate.** [The record for A10](../docs/decisions/a10-stream-data-rate.md): 3.28 MB per second, and what the recorded file holds.
3. **Risks.** The notes on A4, A5 and A10 in [Risks](../docs/risks.md).
4. **Protocol.** The console closes the `chat` channel.
5. **Privacy.** `.gitignore` now names `*.h264`, so a recording of the console screen is not committed by mistake. The owner's file was in the repository folder, untracked.

## How the file was read

The agent ran a script on the owner's machine that counts the NAL units of the file by type and reads the first sequence parameter set. `ffprobe` is not installed. The script is not in the repository. The file went to no service.

## Results

- A4 holds for the SDP and the candidates. Its second part, the recovery of lost packets, is not shown: the run had no loss.
- A5 holds in the form that A6 left: in-band channels with a protocol string.
- A6 is confirmed for the labels and the protocol strings.
- A10: 3.28 MB per second at 2560 by 1440 and about 60 frames per second.

## Findings for later phases

- The stream is 2560 by 1440, Main profile, level 5.1. Phase 5 must take the size from the stream and must check that the decoder supports this profile and level.
- A keyframe follows the client's request on the control channel.

## Deviations from the spec

None.

## Verification

No code changed, so no test was run. The figures of the records come from the output that the owner pasted and from the script's output on the file.

Unverified: loss recovery, the keepalive request with the real service (the run was shorter than its interval), and everything listed under "What this does not settle" in the two records.
