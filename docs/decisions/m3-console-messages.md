# The console's messages on the message channel

Captured by the owner on 2026-12-10, on Windows, with `seriousx record --capture <folder> --seconds 15` on the branch `feat/capture-console-messages` (commit `35708cf`). The agent read the captured files on the owner's machine. This file gives the fields and the types of their values. It holds no value that describes the owner's console or its use, and no value of that one session.

The question, from the owner: the client logs "console message not handled" for the targets `/streaming/properties/titleinfo` and `/streaming/touchcontrols/showlayoutv2`. What data comes with them?

## What was captured

The console sent three messages in the 15 seconds, all in the first second after the client's `Handshake` message. Each is a JSON object, sent as text in a binary data channel message. The console writes the keys in alphabetical order.

### 1. The answer to the handshake

| Field | Type | Holds |
|---|---|---|
| `type` | text | `HandshakeAck` |
| `version` | text | `messageV1`, the protocol string of the channel |
| `id` | text | The `id` of the client's `Handshake` message, unchanged |
| `cv` | text | A correlation vector: a base text, then numbers separated by dots |

### 2. `/streaming/properties/titleinfo`

| Field | Type | Holds |
|---|---|---|
| `type` | text | `Message` |
| `target` | text | `/streaming/properties/titleinfo` |
| `id` | text | A UUID in braces, `{...}` |
| `cv` | text | A correlation vector, longer than that of the answer to the handshake |
| `content` | text | A JSON text; see below |

The JSON text in `content` is an object:

| Field | Type | Holds |
|---|---|---|
| `titleid` | text | Eight hexadecimal digits: the ID of the title |
| `titleaumid` | text | The application ID of the title. It can be empty. |
| `focused` | true or false | Taken to say whether a title has the focus. Not verified. |
| `state` | number | Meaning not known. |

### 3. `/streaming/touchcontrols/showlayoutv2`

The outer fields are those of the second message, with the target `/streaming/touchcontrols/showlayoutv2`. The JSON text in `content` is an object:

| Field | Type | Holds |
|---|---|---|
| `layoutId` | text | Taken to name a layout of on-screen touch controls. It can be empty. |

## What this means for the client

- **Neither message needs an answer.** The reference prints the first and ignores the second, and the stream runs without one. Their type is `Message`, not `TransactionStart`.
- **The title message tells the client what is running.** A later phase can show it, or use it to choose a controller layout. No requirement asks for either today.
- **The touch layout message has no use in this client**, which has no touch controls.
- **The console repeats the `id` of the handshake.** A client could check it. The reference does not.
- **The log is right to leave the content out.** The title message names what runs on the console.

## What this does not settle

- **When the console sends these messages again.** Most likely when the title changes; the run was too short and did not change the title.
- **The values of `state`**, and the meaning of `focused`.
- **Other targets.** A longer session, a game start or a system dialog may bring messages that this run did not see. The reference names two more: `/streaming/sessionLifetimeManagement/serverInitiatedDisconnect` and `/streaming/systemUi/messages/ShowMessageDialog`.
- **The messages on the `control` and `input` channels.** They were not captured.
