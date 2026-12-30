# Data

The client has no database. It holds these items.

| Item | Stored in | Notes |
|---|---|---|
| 2026-12-11 | Added | The highest stream resolution setting (T133). |
| 2026-12-11 | Added | The start of a session setting and the last console's state file (T134). |
| Refresh token | The operating system's credential store, through `keyring-core`. On Windows the credential has "Local" persistence, so it does not roam to other machines. Fallback on Linux, when the system has no credential store: the file `refresh-token` in `$XDG_DATA_HOME/seriousx/`, or in `~/.local/share/seriousx/`. The file is not encrypted; it has mode 0600 in a directory with mode 0700. Windows has no fallback. On Android it is encrypted with a key in the Android Keystore, in the app's own storage, without a fallback, and nothing of the app goes into a backup or to another device (#267). | The only token the client stores (R11 in [Constraints](constraints.md)). "Sign out" deletes it. |
| Accounts | `accounts.json` in the client's state folder: for each account a random ID, its Xbox user ID and its gamertag, and which is in use. The refresh token of each is where the one token is, in an entry or a fallback file of its own. The files of the first account are in the state folder itself, and those of each other one in `accounts/<ID>/` there. Signing out of an account deletes its token, its files and its line. (#286) | They name the user: never logged, and sent nowhere from here. The user ID tells whether a new sign-in is for an account that is there already. The file is the user's alone on Unix. There is no lock between the accounts. |
| The snap's files | In the snap, the folders for configuration, data, state and cache are in `~/snap/seriousx/common/`. The sign-in of each account is in `data/seriousx/sealed-refresh-token`, encrypted with a key from the desktop's secret for the snap. (#297) | The secret and the key are never written or logged, and are wiped from memory. The snapshots that snapd makes when the snap is removed leave the sign-in out. |
| Web token, streaming tokens, MSAL token | Memory only. | Derived from the refresh token. There is one streaming token for the consoles and one for Xbox Cloud Gaming (#234), requested only when it is first needed. See [Authentication](authentication.md). |
| Client ID | A built-in default: the client ID of the reference project `xal-node`, one constant in `crates/app/src/config.rs`. The key `client_id` in the `[auth]` table of the user's `seriousx.toml` replaces it. The file is optional. The file is in `%APPDATA%\seriousx\` on Windows, and in `$XDG_CONFIG_HOME/seriousx/` or `~/.config/seriousx/` on Linux. | The owner decided on 2026-12-10 to build the default in. A client ID is not a secret. The client does not write the file. See risk K1 in [Risks](risks.md). |
| Input device | The key `input_device` in the `[input]` table of the user's `seriousx.toml`, optional: the name of a controller as `seriousx controllers` prints it, or `keyboard and mouse`, or `virtual pad` ([#202](https://github.com/bizzehdee/seriousx/issues/202)). The option `--input-device` of `play` replaces it for one run. | Decided by the owner on 2026-12-10 (T109). Without it, the client follows the first connected controller. The client does not write the file. |
| Virtual pad | The `[virtual_pad]` table of `seriousx.toml`, optional: `mouse` (`left_stick` or `right_stick`, the default), `sensitivity` (0.1 to 10 in steps of 0.1; without it, 1), and in `[virtual_pad.keys]` each part of the pad whose keys differ from the default layout, as a list of W3C `code` key names and `MouseLeft`, `MouseRight`, `MouseMiddle`, `MouseBack` or `MouseForward` (`a = ["KeyR", "Space"]`, `guide = []` for none). The settings window writes only what differs from the default. ([#202](https://github.com/bizzehdee/seriousx/issues/202)) | Used only to make gamepad states from the window's keys and mouse; the keys pressed are never logged or sent, only the gamepad state. |
| Settings that the client does not know | Tables and keys of `seriousx.toml` that this version does not know, as a newer one can write them, are ignored, and stay when the settings are saved, except inside `[buttons]`, `[virtual_pad]` and `[profiles]`, which are written whole ([#265](https://github.com/bizzehdee/seriousx/issues/265)). | A key with a typing error is ignored too. A known key with a wrong value stops the client with an error. |
| Input system | No longer stored (#193). A `system` key left in the `[input]` table of `seriousx.toml` is ignored, and the settings window removes it when it saves. | Never sent. |
| Highest stream resolution | The key `max_resolution` in the `[video]` table of `seriousx.toml`, optional: `full` or `reduced`. Without it, `full`, and `reduced` in the Android app. `--max-resolution` of `play` and `record` replaces it. | Sent to the service only as the system name in `x-ms-device-info`. |
| View mode | The key `view_mode` in the `[video]` table of `seriousx.toml`, optional: `native` (the default), `stretch` or `crop` ([#269](https://github.com/bizzehdee/seriousx/issues/269)). | Used only by the renderer; never sent. |
| Scaling filter | The key `scaling_filter` in the `[video]` table of `seriousx.toml`, optional: `bilinear` (the default), `catmull-rom`, `fsr1`, `fsr1-sharpened`, `lanczos3`, `nis` or `nis-sharpened`. `--scaling-filter` of `play` replaces it. | Used only by the renderer; never sent. |
| Audio catch-up | The key `catch_up` in the `[audio]` table of `seriousx.toml`, optional: `drop` (the default) or `speed-up`. `--audio-catch-up` of `play` replaces it. | Used only by the sound's output; never sent. |
| Network receive buffer | The key `receive_buffer_kib` in the `[network]` table of `seriousx.toml`, optional: a whole number of KiB from 256 to 16384; without it, 2048. `--receive-buffer` of `play` replaces it. (#194) | Used only by the client's own socket; never sent. |
| Cloud region | The key `region` in the `[cloud]` table of `seriousx.toml`, optional: the name of a region; without it, or empty, Microsoft's choice. `--cloud-region` of `cloud` and `play` replaces it. The names of the regions offered are in memory only. (#238) | Used only to choose which of Microsoft's servers the cloud's requests go to; the name is not sent. The name tells roughly where the user is, so it is never logged. |
| Notifications | The keys `installs` and `friends` in the `[notifications]` table of `seriousx.toml`; on and off without them. (#258) | The desktop is given the name of a game or of a friend, which some systems show on the lock screen: friends are off by default. Neither is logged. Who is online is held in memory only. |
| Tell of unlocked achievements | The key `achievement_notice` in the `[session]` table of `seriousx.toml`; without it, off. (#260) | The achievements are held in memory for the session, and never logged. |
| Check for new versions | The key `check` in the `[updates]` table of `seriousx.toml`: `true` or `false`; without it the user has not been asked yet, and nothing is checked. (#218) | GitHub sees the network address of a computer that asks, so it is asked only after the user said yes. The answer is held in memory only. |
| Cloud games in the library | The key `library` in the `[cloud]` table of `seriousx.toml`, optional: `show` (the default), `split` or `hide`. With `hide`, the list and the art kept before stay in the state folder until the library is cleared or the user signs out. (#246) | Used only by the window; never sent. |
| Store country | The key `country` in the `[store]` table of `seriousx.toml`, optional: a code such as `GB`. Without it, or with one that the client does not know, the system's region. (#291) | Goes only into the requests of the store. Never logged. |
| Relay to OBS | The keys `enabled` (`true` or `false`, the default) and `port` (a whole number from 1024 to 65535; without it, 23550) in the `[relay]` table of `seriousx.toml`, optional. `--relay` of `play` replaces both for one run. (#206) | The port is used only to send the stream to `127.0.0.1`; never sent elsewhere. The stream itself is not stored. |
| Instant replay | The keys `enabled` (`true` or `false`, the default) and `seconds` (a whole number from 10 to 300; without it, 30) in the `[replay]` table of `seriousx.toml`, optional. `--replay` of `play` replaces both for one run. While a session runs with it on, the last stretch of the console's video and sound, in memory only. A saved replay is a file `seriousx-replay-<date>-<time>.ts` in the recordings folder, else the Videos folder. (#207) | The memory is about 2.5 MB a second at 20 Mbit/s, and is let go when the session ends. A saved file holds what the console showed and played; on Unix only the user can read it, and the log never names its path. |
| Screenshot | The key `folder` (a whole path) in the `[screenshot]` table of `seriousx.toml`, optional; without it, the Pictures folder, else home. A screenshot is a file `seriousx-screenshot-<date>-<time>.png` in that folder. The picture is held in memory only from the press until its file is written. (#208) | A file holds what the console showed; on Unix only the user can read it, and the log never names its path. |
| Profiles | The `[profiles]` table of `seriousx.toml`, optional: a table for each game by its title ID, eight hexadecimal digits (`[profiles.6659117A]`), with `scaling_filter` as in `[video]`, and `buttons` and `virtual_pad` tables as `[buttons]` and `[virtual_pad]` are written. Written by the settings window in a session with "Use for this game only" on, and removed with it off ([#214](https://github.com/bizzehdee/seriousx/issues/214)). | A title ID tells what the user plays: it is never logged or sent, and the file is the user's alone on Unix. Used only to choose the settings while that game runs. |
| Language | The key `language` in the `[interface]` table of `seriousx.toml`, optional: `en`, `fr`, `es` or `pt-BR`; without it, the system's language. (#243) | Used only to choose the window's texts, which are built into the program; never sent. |
| Start of a session, and the last console | The key `start` in the `[session]` table of `seriousx.toml`, optional: `only-console` (the default), `last-console` or `never`. The server ID of the last console whose session showed a picture, in `session.toml` in the client's state folder (`$XDG_STATE_HOME/seriousx`, else `~/.local/state/seriousx`; `%LOCALAPPDATA%\seriousx` on Windows), next to `window.toml`. Signing out and `seriousx sign-out` delete that file ([#280](https://github.com/bizzehdee/seriousx/issues/280)). | The server ID is never logged. The state folder is the user's alone on Unix (0700). |
| Library | `library.json` in the client's state folder (as `session.toml`): for each console, by server ID, its installed games as Xbox Live lists them (product ID, title ID, name, when last played, package family name, its size (#253)), last played first. The art of each game, a PNG of 300 by 300 pixels, as `art/<product ID>.png` in the same folder. Both are written by the library ([#212](https://github.com/bizzehdee/seriousx/issues/212)); "Clear library" in Settings, signing out and `seriousx sign-out` delete both ([#280](https://github.com/bizzehdee/seriousx/issues/280)). | They say what the user plays: never logged, and sent only to Xbox Live: the package family names to TitleHub for the art, and a product ID to launch that game. The art is fetched from Microsoft's image server with no token. The folder is the user's alone on Unix (0700), and each file 0600. A file that cannot be read counts as empty. |
| Cloud games | `cloud-library.json` in the client's state folder (as `session.toml`): the games that the account may play in Xbox Cloud Gaming (title ID, product ID, name, and the path of its art), last played first. Written by "My library", `seriousx cloud` and `seriousx play --cloud`. The art, PNGs of 300 by 300 pixels, as `cloud-art/<product ID>.png` in the same folder, the 500 used last. "Clear library" in Settings, signing out and `seriousx sign-out` delete both. (#236, #237) | They say what the user may play: never logged. The product IDs go to the Game Pass catalogue for the names, with no token and nothing about the user, and a title ID to Xbox Cloud Gaming to start that game. The art is fetched from Microsoft's image server with no token. The files are 0600 on Unix. A file that cannot be read counts as empty. |
| Favourite and hidden games | `library-marks.json` in the client's state folder: the product IDs of each. Signing out and `seriousx sign-out` delete it; "Clear library" does not, as the marks cannot be asked for again. (#256) | Says what the user plays and hides: never logged and never sent. The file is the user's alone on Unix. |
| Shortcuts of games | On Linux, `com.bizzeh.seriousx.game-<product ID>.desktop` in `applications/`, and the icon in `seriousx/shortcut-icons/`, both in the user's data folder. On Windows, `<game>.lnk` on the desktop, and the icon in `shortcut-icons` in the client's state folder. Made and removed by the user on the game's page. (#257) | Holds the game's name, its product ID, and the console's ID. Never logged. The name is only a label: the command holds the program's path and checked IDs. |
| When and how long games were played | In memory only, for the order of the library: the time of every title of the account's history, and the minutes of the library's games. (#259) | Says what the user plays: never logged and never kept. |
| Free space of the console's drives | In memory only, for the console shown. (#255) | Drive names and sizes are never logged. |
| Details and order of the library's games | `game-details.json` in the client's state folder: for each game of the library, by product ID, its title ID (#249), its genres, its kinds of players, and whether it is made for Series X and S and plays on Xbox One. `library-view.json` in the same folder: the order chosen. "Clear library", signing out and `seriousx sign-out` delete the details; the order stays. The filter is in memory only. (#247) | The product IDs say what the user plays: never logged, and sent only to the Game Pass catalogue, with no token and nothing about the user. The files are the user's alone on Unix. |
| Progress in a game | In memory only, while the page of the game shows: when it was last played, for how long, the gamerscore and the achievements. The achievements' icons, at most 300, in memory until the library is cleared, the user signs out or the client closes. (#249) | They say what the user plays: never logged, nor the requests' addresses. The user's own Xbox ID and the game's title ID go to Xbox Live only; the icons are fetched from Microsoft's image server with no token. |
| Owned games | `owned-library.json` in the client's state folder: for each console game that the account owns, its product ID, its name and the path of its art, and the product IDs of the owned games that are not for a console. (#252) | They say what the user bought: never logged, nor how many. The file is the user's alone on Unix. "Clear library" and signing out delete it. |
| Search of the store | In memory only: the text, the games found and their art, until the next search, a sign-out or the client's end. (#292) | Says what the user may buy: never logged and never kept. The text goes to Microsoft without a token. The address opened in the browser holds the product ID only. |
| Installs | In memory only: which owned games are being installed on the console shown, and how far. (#252) | Never logged. |
| Friends | In memory only, and gone when the user signs out or the client closes: each friend's gamertag, picture, whether the friend is online, what the friend plays with its title ID, and the day last seen. (#250, #262) | Other people's personal data: never on disk and never logged. Real names, places and biographies in the answer are not read. The pictures are fetched from Microsoft's image server with no token. |
| Captures shown | In memory only: the names and sizes of the recordings, replays and screenshots in the two folders, and at most 120 small pictures of screenshots, until the client closes. (#261) | Pictures of what the user did: nothing leaves the computer, and no name or path is logged. |
| Captures on Xbox Live | In memory only, until the user signs out or the client closes: for each capture of the user its ID, game, day, length, size, and the address of its small picture, and at most 200 of those pictures. A capture that the user saves becomes a file in the folder for screenshots or recordings, readable by the user alone on Linux. (#266) | Never logged. The address of a file lets anyone read it, so it is asked for again for each download, and is never kept, shown or logged. |
| Recorded API responses | Test fixtures in the repository. | All tokens removed before the response is saved. |

A token must never appear in a log, an error message, a test fixture or a commit.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-30 | Added | The snap's folders, and its encrypted sign-in (#297). |
| 2026-12-30 | Added | The store's country and search (#291, #292). |
| 2026-12-28 | Added | The list of accounts, and the files of each (#286). |
| 2026-12-27 | Fixed | Signing out also deletes the consoles' games, their art and the last console (#280). |
| 2026-12-27 | Added | The view mode setting (#269). |
| 2026-12-27 | Changed | The resolution without a setting on Android (#267). |
| 2026-12-27 | Added | The refresh token and the folders on Android (#267). |
| 2026-12-27 | Added | The captures of the user's consoles (#266). |
| 2026-12-27 | Changed | Settings that the client does not know are ignored (#265). |
| 2026-12-26 | Added | The game of a friend opens its page (#262). |
| 2026-12-26 | Added | The "Captures" tab (#261). |
| 2026-12-26 | Added | Achievements during a session (#260). |
| 2026-12-26 | Added | The orders "Last played" and "Most played", and the pick of a game (#259). |
| 2026-12-26 | Added | Notifications of the desktop (#258). |
| 2026-12-26 | Added | A shortcut that starts one game (#257). |
| 2026-12-26 | Added | The favourite and hidden games (#256). |
| 2026-12-26 | Added | The free space of the console's drives (#255). |
| 2026-12-26 | Added | The check for new versions (#218). |
| 2026-12-26 | Changed | The library keeps each game's size (#253). |
| 2026-12-26 | Added | The owned games and the installs (#252). |
| 2026-12-26 | Added | The friends (#250). |
| 2026-12-26 | Added | The progress in a game (#249). |
| 2026-12-26 | Added | The details and the order of the library's games (#247). |
| 2026-12-26 | Added | The setting for the cloud games in the library (#246). |
| 2026-12-26 | Added | The cloud region setting (#238). |
| 2026-12-26 | Changed | The art of the cloud's games, in `cloud-art/` (#237). |
| 2026-12-26 | Added | The cloud's games: `cloud-library.json` in the state folder (#236). |
| 2026-12-26 | Changed | A second streaming token, for Xbox Cloud Gaming (#234). |
| 2026-12-26 | Added | The language of the window (#243). |
| 2026-12-20 | Added | The library: `library.json` and the art in the state folder ([#212](https://github.com/bizzehdee/seriousx/issues/212)). |
| 2026-12-20 | Added | Profiles: the `[profiles]` table, with the title IDs of games that have their own settings ([#214](https://github.com/bizzehdee/seriousx/issues/214)). |
| 2026-12-20 | Added | Screenshots: the `[screenshot]` table and their files ([#208](https://github.com/bizzehdee/seriousx/issues/208)). |
| 2026-12-19 | Added | The instant replay: the `[replay]` table, the memory it holds and its files ([#207](https://github.com/bizzehdee/seriousx/issues/207)). |
| 2026-12-19 | Added | The relay to OBS: the `[relay]` table ([#206](https://github.com/bizzehdee/seriousx/issues/206)). |
| 2026-12-14 | Added | The virtual pad: `virtual pad` for the input device, and the `[virtual_pad]` table ([#202](https://github.com/bizzehdee/seriousx/issues/202)). |
| 2026-12-14 | Changed | The scaling filter setting takes `nis` and `nis-sharpened` ([#199](https://github.com/bizzehdee/seriousx/issues/199)). |
| 2026-12-12 | Added | The network receive buffer setting ([#194](https://github.com/bizzehdee/seriousx/issues/194)). |
| 2026-12-12 | Changed | The input system setting is removed; an old key is ignored (#193). |
| 2026-12-11 | Added | The input system setting (T146). |
| 2026-12-11 | Added | The audio catch-up setting (T144). |
| 2026-12-11 | Added | The scaling filter setting (T140). |
| 2026-12-10 | Changed | The input device setting also takes `keyboard and mouse`, as the owner decided for T108. |
| 2026-12-10 | Added | The input device setting in `seriousx.toml`, as the owner decided for T109. |
| 2026-12-10 | Changed | The client ID has a built-in default that `seriousx.toml` replaces, as the owner decided. The configuration file is optional. |
| 2026-12-10 | Changed | The location and the protection of the fallback file for the refresh token. |
| 2026-12-10 | Changed | The refresh token is stored through `keyring-core`, with "Local" persistence on Windows. |
| 2026-12-10 | Changed | The client ID comes from the user's `seriousx.toml` and has no default in the repository, as the owner decided. |
| 2026-12-10 | Created | The tokens, client ID and recorded responses, and where each is stored. |
