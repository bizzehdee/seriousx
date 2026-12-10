# T105: Capture of the console's messages on the message channel

## Source

- The owner's question of 2026-12-10 about two log lines, "console message not handled", with the targets `/streaming/properties/titleinfo` and `/streaming/touchcontrols/showlayoutv2`: "what was the data that came with those?" The client keeps only the type and the target of such a message, so the answer is not known.
- The owner's decision of 2026-12-10: "yes, add that to capture".
- [The spec of T44](spec-TASK-44.md), which added `seriousx record --capture <folder>`.

## Scope

The task has two parts. The second needs a run by the owner.

Part 1:

- `seriousx record --capture <folder>` also saves each message that the console sends on the `message` channel, as a file `message-001.json`, `message-002.json` and so on, in arrival order. This includes the console's answer to the handshake.

Part 2, after the owner's run:

- A record of the shape of the two messages in `docs/`: their fields and the types of the values, and not the values.

Out of scope:

- The messages on the `control` and `input` channels.
- An answer of the client to any of these messages.
- Fixtures. A fixture of a message is a later decision, once its content is known.

## Design

- `RecordOptions` gains an optional function that receives each such message. The recording calls it; the command line gives one that writes the file. The recording itself knows nothing of files, as before.
- At most 100 messages are saved in one run, so that a console cannot fill the disk. The run reports how many were left out.

## Security and privacy

- A message can name what the console is running. It goes to the capture folder only: never to the log, the output or an error. The log keeps naming the type and the target only.
- The folder rules of T44 apply: it must not exist, nothing is overwritten, it is for the user only on Linux, and `/captures/` is ignored by Git.
- The record of part 2 holds field names and value types, and no value that describes the owner's console or its use.

## Done when

- Part 1: tests pass on Windows and Linux for the messages being saved in order, for messages of other channels not being saved, and for the limit.
- Part 2: the record exists.
