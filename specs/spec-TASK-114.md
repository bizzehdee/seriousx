# T114: The running title's name in the window title

## Source

- Phase document: [Phase 8](../tasks/task_phase_8.md): the window title is "SeriousX - <title>"; it follows each `titleinfo` message, and it is "SeriousX" alone while no title is known.
- Decision: [Where the name of the running title comes from](../docs/decisions/m7-title-name.md): Xbox Live's TitleHub by title ID (A), by package name when A fails and the message has one (B), and the title ID while the answer is awaited or when both fail. The XUID is read from the web token's claims and kept in memory only; nothing of the XUID, the title or its name is logged.
- Requests: [the extract](../research/extracts/title-name-sources.md).

## Behaviour

- Each `/streaming/properties/titleinfo` message sets the title at once to "SeriousX - <title ID>" (the eight hexadecimal digits as sent), unless its name is already known in this run, and then to "SeriousX - <name>" when TitleHub answers. Every message is followed, whatever its `focused` value, whose meaning is not verified.
- Names are looked up one at a time, in order. A name that arrives after a newer message is not shown. Each name found is kept for the run, by title ID.
- A: `GET https://titlehub.xboxlive.com/users/xuid(<xuid>)/titles/titleid(<title ID in decimal>)/decoration/detail`. B: `POST https://titlehub.xboxlive.com/titles/batch/decoration/detail` with `{"pfns": ["<pfn>"], "windowsPhoneProductIds": []}`, where the package family name is `titleaumid` up to its `!`. Both with `x-xbl-contract-version: 2`, `Accept-Language` and `Authorization: XBL3.0 x=<user hash>;<web token>`. A is skipped when the web token has no XUID. The name is the first title's `name`, with control characters removed and cut to 100 characters; an empty name is no name.
- `Accept-Language`: on Unix the language of `LC_ALL`, else `LC_MESSAGES`, else `LANG` (`en_GB.UTF-8` gives `en-GB`); otherwise, and on Windows, `en-US`.
- A failed lookup leaves the title ID, with a note in the log with the request (A or B) and the HTTP status or the kind of error; no retry, and no sign-out on HTTP 401.
- When the session ends, the title is "SeriousX" again.
- `seriousx play` follows the same rules; `seriousx record` has no window and makes no lookup.

## Units of work

1. **XUID.** `crates/auth/src/xbox.rs`: `XboxToken` gains `xuid: Option<String>` from the first `xui` claim's `xid`, kept out of `Debug`. `Service::XboxTitleHub` names the service in errors. Tests: a token response with and without `xid`.
2. **Message.** New `crates/app/src/title_info.rs`: the title ID and the package family name of a `titleinfo` message, from the outer JSON and its `content` text. `live_session.rs`: `FrameSink::title`, with a default that does nothing, called for each such message. Tests: a message as captured in shape, one with an empty `titleaumid`, other targets and bad JSON give nothing; a sink is told of a message through a scripted session.
3. **Lookup.** New `crates/app/src/title_hub.rs`: requests A and B against a base URL that a test can set, and the name from the answer. Tests with `wiremock`: A answers; A fails and B answers; both fail; no XUID skips A; the headers; a name with control characters.
4. **Window.** `play.rs`: a task for each session that takes the messages in order, keeps the names, and sends the window's title to the window thread, which sets it; the title is reset when the session ends. The window title text, tested. Done when the workspace checks pass.
5. **Documents and owner check.** `docs/features.md` and `docs/protocol.md` if it lists the services the client calls, each with a revision row. The owner, on Linux: in a session, the window title shows the running game's name, changes when another game or the dashboard is started, and is "SeriousX" on the picker after the session. Done when the owner reports it.

## Done when

- The tests of units 1 to 3 pass, and `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` pass.
- The owner's check of unit 5 is reported, including whether TitleHub answered this client's token.
- T114 is ticked.
