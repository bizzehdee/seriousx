# Risks

## Unverified assumptions

An item is untested until a file in [`docs/decisions/`](decisions/) records its result. Verify each one when its milestone starts.

A1 holds with the reference client ID: the owner signed in on 2026-12-10 and received a streaming token. See [the first live sign-in](decisions/a1-first-sign-in.md). A later start with the stored refresh token also works: see [the acceptance run](https://github.com/bizzehdee/seriousx/issues/21).

A2 is untested, and will stay so. The owner decided on 2026-12-10 to use the reference client ID for now, and on 2026-12-13 to keep signing in with the client ID of an official app, as other projects do, and dropped the test of a self-registered one ([T103](https://github.com/bizzehdee/seriousx/issues/103)).

A3 no longer applies: the owner decided on 2026-12-10 not to use `xal`. See [the A3 desk check](decisions/a3-xal-desk-check.md).

A9 holds for a console in Sleep: on 2026-12-10 the session start woke the owner's console, and the session was ready in 8.3 seconds. A console set to the energy-saving shutdown is not tested. See [the A9 record](decisions/a9-wake-from-sleep.md).

A6 is false for the IDs and true for the protocol strings: the current reference source sets no data channel ID and opens each channel in-band. See [the A6 record](decisions/a6-data-channels.md).

A4 and A5 hold with a console, from the owner's run of 2026-12-10: a console accepts the offer of `str0m` 0.26.0, `str0m` accepts the console's answer and candidates, and the data channels open in-band with their protocol strings. The recovery of lost packets is the one part of A4 that no run has shown. See [the record of the connection](decisions/a4-a5-console-connection.md) and [the `str0m` desk check](decisions/m3-str0m-desk-check.md).

A10 is measured: 3.28 and about 2.95 MB per second in two runs, for a stream of 2560 by 1440 at about 60 frames per second. See [the A10 record](decisions/a10-stream-data-rate.md).

| # | Assumption | Verify in | If it is false |
|---|---|---|---|
| A1 | The device code flow works with the client ID in use, and its tokens produce a streaming token. | M1 | Use the redirect flow. The user copies the final URL into the client by hand. |
| A2 | A self-registered app ID cannot obtain a streaming token, so the client must use the client ID of an official app. | M1 | Use a self-registered app ID. This removes risk K1. |
| A3 | `xal` covers the token chain up to the XSTS token on the current Xbox services. | M1 | Port the missing steps from `xal-node`, or use the maintained fork of `xal` from the Xodus project. |
| A4 | `str0m` accepts the console's SDP and ICE candidates, and recovers lost packets (NACK and RTX). | M3 | Replace the transport behind its trait. Candidates: `rtc` (webrtc-rs), `rustrtc`. |
| A5 | `str0m` can set the fixed ID and protocol string of each data channel. Its test suite shows this, but not with a console. | M3 | Same as A4. |
| A6 | The data channel IDs and protocol strings in [Protocol](protocol.md) are current. | M3 | Take the values from the current `xbox-xcloud-player` source. |
| A7 | `gpu-video` returns each frame immediately. It contains a frame sorter that could hold frames. Holds at the desk for the recorded stream, when the decoder is told the end of each picture: see the [desk check](decisions/m4-decode-render-desk-check.md#frame-delay-a7). Holds on a GPU: measured on the NVIDIA GPU on Windows (T57) and the AMD GPU on Linux (T63). | M4 | Signal the end of each picture to the decoder. Log the number of frames the sorter holds; it follows a field of the console's stream. Each held frame adds about 16 ms at 60 frames per second. |
| A8 | `gpu-video` works on the Windows target with the installed GPU driver. Holds on the NVIDIA GPU of the Windows target machine: see the [A8 record](decisions/a8-gpu-video-on-windows.md). The Intel GPU of that machine cannot decode, and the client passes it over. | M8 | Build the FFmpeg fallback decoder for Windows earlier than planned. |
| A9 | The client can wake a console that is in Sleep mode. | M2 | Document that the console must be on. |
| A10 | A Remote Play stream needs about 1 to 3 MB per second. This is an estimate. | M3 | No design change. Record the measured value. |

## Known risks

| # | Risk | Response |
|---|---|---|
| K1 | The client depends on the client ID of an official app. Microsoft can block that use. | The client ID is a setting. Its built-in default is one constant in the configuration module, and `client_id` in `seriousx.toml` replaces it without a new build. No other code holds it. The owner accepts the risk: on 2026-12-13 they decided not to test a self-registered ID (A2). |
| K2 | The streaming API is private. Microsoft can change it without notice. | Keep all API details inside `signalling` and `auth`. Keep recorded responses as tests. |
| K3 | `xal` states that it is unofficial and that Microsoft does not endorse it. An unofficial client may conflict with the Xbox terms of service. | The owner must check the terms before any distribution. This is the owner's decision, not the agent's. |
| K4 | `gpu-video` is at version 0.5.0 and is partly documented. | Pin exact versions. Wrap each crate behind the project's own traits. |
| K5 | Vulkan Video support depends on the GPU driver. Some drivers do not expose it. | Run the `vulkaninfo` check in M0. Build a fallback decoder when a real device fails. |
| K6 | The Microsoft Services Agreement, section 8.b.vii, does not allow access to the services by unauthorized third-party applications. A cloud session also uses the account's monthly playtime. See [the record](decisions/cloud-gaming.md). | The owner decided on 2026-12-26 to build it, told of both (#233). No cloud session starts without the user asking for that game. |

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-26 | Changed | K6: the owner decided to go on with cloud gaming (#233). |
| 2026-12-26 | Added | K6: the terms of Xbox Cloud Gaming and its playtime limits (#233). |
| 2026-12-13 | Changed | A2 and K1: the owner keeps the client ID of an official app, and A2's test (T103) is dropped. |
| 2026-12-11 | Changed | Links to tasks, bugs, specs and summaries point at their GitHub issues and milestones, where they moved. |
| 2026-12-11 | Changed | A8 holds on the NVIDIA GPU of the Windows target machine, from T85. |
| 2026-12-10 | Changed | A7 holds on a GPU on both target machines, from T57 and T63. |
| 2026-12-10 | Changed | A7 holds at the desk for the recorded stream, from the desk check of `gpu-video` 0.5.0. |
| 2026-12-10 | Changed | A10: the figure of the second run. |
| 2026-12-10 | Changed | A4 and A5 hold with a console, except for loss recovery, which no run has shown. A10 is measured. |
| 2026-12-10 | Changed | A4 and A5: desk check of `str0m` 0.26.0. |
| 2026-12-10 | Changed | A6: the reference source has the protocol strings and no fixed data channel IDs. |
| 2026-12-10 | Changed | A9 holds for a console in Sleep, from the owner's run. |
| 2026-12-10 | Changed | K1: the client ID has a built-in default that the configuration file replaces, as the owner decided. |
| 2026-12-10 | Changed | A1: the refresh with the stored token works with the reference client ID, from the acceptance run. |
| 2026-12-10 | Changed | A1 holds, from the owner's first live sign-in. A2 is untested by the owner's decision. |
| 2026-12-10 | Changed | A3 no longer applies and K4 no longer names `xal`, because the owner decided not to use `xal`. |
| 2026-12-10 | Created | Assumptions A1 to A10 and risks K1 to K5 from the owner's handover. |
