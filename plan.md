# SeriousX: project plan

## Purpose

A person who owns an Xbox console wants to play it from a Linux or Windows PC. Existing open-source clients use Electron, and some third-party apps have changed between free and paid. SeriousX is a native Xbox Remote Play client written in Rust. It streams games from the user's own console, with no browser runtime, no dependency on third-party apps, and the lowest possible added delay. Microsoft names the Remote Play service "xHome".

## Users

- **Console owner.** Has an Xbox console and a Microsoft account that is signed in on that console. Needs to sign in one time, select a console, start a session, and play with a gamepad with video, audio and rumble.

## Scope

**In scope for version 1**

- Sign-in with a Microsoft account.
- List the consoles on the account and start a session.
- Video, audio, gamepad input and rumble.
- Keyboard and mouse input, and a choice of the input device.
- A minimal UI: sign-in screen, console picker, stream view, latency overlay, settings window. The stream window runs windowed or fills the screen.
- The window in more than one language: English, French, Spanish and Brazilian Portuguese (#243). See [Features](docs/features.md#language).
- Xbox Cloud Gaming: the games that the signed-in account may play in the cloud, beside those on the console (#234 to #237). See [the record](docs/decisions/cloud-gaming.md).
- A page for each game, with the user's progress and achievements (#249), and the list of the user's friends with who is online (#250). See [Features](docs/features.md#friends).
- The recordings, replays and screenshots that the client saved, and saving those that a console uploaded to Xbox Live (#261, #266). See [Features](docs/features.md#captures).
- Installing the games that the account owns on a console, and uninstalling games, from the library (#252, #253). See [the record](docs/decisions/install.md).
- Searching the Xbox store with prices, and buying on Microsoft's own page in the browser, on the desktop only (#289). See [the record](docs/decisions/store.md).
- Packages for Windows and Linux. See [Features](docs/features.md#packages).
- A software decoder and a software renderer, which the user can force, and a choice of the highest stream resolution if the service offers one.
- A controller input system of the client's own, on each system's interfaces, in place of `gilrs`, which the owner decided on 2026-12-12 to remove (#193). See [Features](docs/features.md#controller-input-system).
- An optimisation pass over the project's own code and its crates, for less delay, processor and GPU use, and failure, with every feature kept. See [Tasks](https://github.com/bizzehdee/seriousx/milestones?state=all).

**Out of scope for version 1**

- macOS. It comes later, when the owner has a Mac to test with.
- Android. It comes after version 1, as an APK to install by hand and an Android App Bundle for Google Play, as the owner asked. The APK is being built (#267), after the research (#220). See [Future backends](docs/future-backends.md#android).
- Fallback decoders and fallback renderers other than the software decoder and the software renderer. They are planned, not built. See [Future backends](docs/future-backends.md).
- Touch controls, text and voice chat, parties, and adding or removing friends.

## Documents

| Document | Covers |
|---|---|
| [Features](docs/features.md) | Every feature, what it does, and its status. |
| [Stack](docs/stack.md) | The crate selected for each layer, and why. |
| [Data](docs/data.md) | The tokens and other data the client holds, and where each is stored. |
| [Integrations](docs/integrations.md) | The Microsoft and Xbox systems the client calls. |
| [Constraints](docs/constraints.md) | The fixed requirements R1 to R11, the project name and the licence. |
| [Architecture](docs/architecture.md) | Workspace layout, dependency rules, core interfaces, backend selection and recovery. |
| [Authentication](docs/authentication.md) | The sign-in flow, the tokens, and the structure of the `auth` crate. |
| [Protocol](docs/protocol.md) | The session flow, media, data channels and input. |
| [Risks](docs/risks.md) | The unverified assumptions A1 to A10 and the known risks K1 to K6. |
| [Future backends](docs/future-backends.md) | Decoders, renderers and platforms planned after version 1. |
| [Working rules](docs/working-rules.md) | The rules the code agent follows, and the steps that need the owner. |
| [References](docs/references.md) | The open-source projects used as sources of truth. |
| [Decisions](docs/decisions/) | One short file per verified assumption. |
| [Design](docs/design/logo.md) | The logo: its reference SVG, shapes and colours. |
| [Interface](docs/design/interface.md) | How the client's screens look: colours, type, sizes and the rules for them. |
| [Tasks](https://github.com/bizzehdee/seriousx/milestones?state=all) | Delivery phases as GitHub milestones, and tasks and bugs as GitHub issues. |

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-30 | Added | Searching the store, with the purchase in the browser, is in scope, as the owner asked (#289). |
| 2026-12-27 | Changed | The Android APK is being built, as the owner asked (#267). |
| 2026-12-27 | Added | The captures tab, with the captures of the user's consoles, is in scope, as the owner asked (#261, #266). |
| 2026-12-26 | Added | Uninstalling games is in scope, as the owner asked (#253). |
| 2026-12-26 | Added | Installing owned games on a console is in scope, as the owner asked (#252). |
| 2026-12-26 | Changed | The page of a game and the list of friends are in scope, as the owner asked, and every kind of chat is out (#249, #250). |
| 2026-12-26 | Changed | Xbox Cloud Gaming is in scope, as the owner decided after its check (#233). It was out of scope before. |
| 2026-12-26 | Added | The window in more than one language is in scope, as the owner asked (#243). |
| 2026-12-20 | Added | Android is planned after version 1, as an APK and an Android App Bundle, as the owner asked (#220). |
| 2026-12-12 | Changed | The client's own controller input system replaces `gilrs`, as the owner decided (#193). |
| 2026-12-11 | Changed | Links to tasks, bugs, specs and summaries point at their GitHub issues and milestones, where they moved. |
| 2026-12-11 | Added | An optimisation pass is in scope, as the owner asked. |
| 2026-12-11 | Added | An own controller input system, chosen beside `gilrs`, is in scope, as the owner asked after T122. |
| 2026-12-11 | Changed | A software decoder, a software renderer and a choice of the highest stream resolution are in scope for version 1, as the owner asked. Fallback backends were all out of scope before. |
| 2026-12-10 | Changed | The document index names the logo's design document (T121). |
| 2026-12-10 | Changed | Keyboard and mouse input, the settings window and the window modes are in scope for version 1, as the owner asked. Keyboard and mouse were out of scope before. |
| 2026-12-10 | Added | Packages for Windows and Linux are in scope for version 1, as the owner decided. |
| 2026-12-10 | Created | Purpose, users, scope and document index, taken from the owner's handover of 10 December 2026. |
