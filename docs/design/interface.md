# Interface

How the client's own screens look, chosen by the owner on 2026-12-22 from mock-ups ([#221](https://github.com/bizzehdee/seriousx/issues/221)): in the manner of a console's own screens, but not a copy of the Xbox's. The code is `crates/app/src/theme.rs`, and this document and the code must agree.

## Rules

- Dark only. Every screen, and every panel over the video, uses the colours, sizes and controls below and no others.
- The red and green of the [logo](logo.md) belong to the logo, the loading bar and the panel of the selected console. They never mark the focus.
- The focus is always the same: a white outline with a gap inside it.
- Red fills only a button that ends something. Green marks only something that is on. A word always says the same as the colour.
- No Xbox logo, no Xbox green (`#107C10`), and no coloured A, B, X and Y.
- No text is smaller than 16 points, so that it can be read on a 24" 1080p monitor at an office viewing distance. The words on the buttons of the [controller's picture](#the-controller) are the exception: where the picture is small, as on a phone, they shrink to stay inside their buttons (#281).

## Colours

| Name | Value | Used for |
|---|---|---|
| Ground | `#121417` | The window, and panels over the video |
| Surface | `#1D2126` | Panels, cards and rows |
| Raised | `#2A3037` | Buttons, lists and the open section |
| Raised, pointed at | `#38404A` | The same, under the pointer |
| Pressed | The control's own colours, 35% of the way to Quiet text | A control while the pointer is held on it; it acts when the button is let go. Never a background |
| Text | `#F3F5F7` | Text, the focus, and the main button's fill |
| Quiet text | `#A9B2BC` | Second lines, help and hints |
| Danger | `#B51C31` | Buttons that end something |
| On | `#1FA64A` | A switch that is on |
| On, small | `#2FCB63` | The dot beside "On" |
| Recording | `#FF4D5E` | The dot of the recording badge |

## Type

Open Sans, Regular and SemiBold, built into the program. The delay overlay keeps a monospace font of the system, so that its figures do not move.

| Use | Size | Weight |
|---|---|---|
| The selected console's name | 44 | SemiBold |
| A screen's title | 30 | SemiBold |
| Tabs and headings | 20 | SemiBold |
| Buttons and settings | 18 | SemiBold on buttons, Regular on settings |
| Everything else | 16 | Regular |

## Measures

The margin at the window's sides is 56 points, and 24 on a window narrower than 900. A button is 44 high with corners of 8; a panel's corners are 14; a game's tile is a square with corners of 10. The focus outline is 3 wide, 3 outside its control.

A game that can be played in the cloud has a white cloud on a Ground badge, 44 by 34, 8 from the top right corner of its tile (#237). When the library is split, each group has a heading of 20 above its first row, in a space 44 high (#246).

The library's filter is a panel over the window, at most 860 wide. A choice is a button, green when it is on, in lines beneath its group's name; its title, its note and its buttons stay in place while the choices scroll (#247).

The page of a game has its art, 176 square, beside its name, what is known of it, and its buttons. An achievement is a Surface row 84 high with its icon at the left, 100 by 56, and its gamerscore and state at the right; one not unlocked has its name in Quiet text and its icon dimmed (#249).

A friend is a Surface row 72 high with a round picture of 48 at the left, and the gamertag above what the friend does. One who is online has a green dot on the picture; one who is not has the name in Quiet text and the picture dimmed (#250).

A game to install has a badge at the top left of its tile, as the cloud has one at the top right: an arrow onto a tray, or the percentage while it is installed. Its page has a bar 420 wide and 8 high for that, white on Raised (#252).

The question before an uninstall is a panel 560 wide over the page. "Cancel" is its main button and has the focus (#253).

A capture is a tile at least 230 wide with a picture of 16 to 9, and beneath it the kind, and the day and size in Quiet text. A video has a triangle in Quiet in the middle of a Raised picture. Its panel is 560 wide over the tab, with "Open" as its main button (#261).

The two places of the captures stand beside the heading, as tabs in the size of the text. A video with a picture has its triangle in Text on a dark circle (#266).

"My games" and "Store" stand beside "My library" in the same way (#292). The store's tiles have square art, and beneath it the name and what the game costs: the price in SemiBold, and during a sale the usual one after it, struck through in Quiet text. Two badges 28 high lie on the art, 8 from its corners: "Game Pass" at the left in Text on Ground, and the discount at the right in Ground on Text. The panel of a game has the same badges beside its price, "Game Pass" on Raised. The library's own line, such as "Updating the library", stands beneath the heading, as the places have its room.

On a window narrower than 900, the tabs stand closer together: 10 points of padding, and 4 between them. The controller's battery is left out where it has no room beside them (#250).

The account in use is a button at the top right, at most 170 wide, with the battery at its left (#286). Where there is no room for both, the battery is left out first, and then the account, which the settings have too. It opens the list of accounts, a panel of 620 over the window, whose "Close" has the focus.

## The controller

The controller buttons view shows a controller drawn by the client (`crates/app/src/controller_outline.rs`), not a picture file. The left half is laid out and the right half mirrors it. The body is Surface and its buttons are Raised, with lines 2 wide in Text, or in Quiet text for what nothing drives. The triggers and bumpers rise from behind the body, and the D-pad is one cross.

## Languages

Every text of the window is in the language files ([record](../decisions/languages.md)), never in the sources. A screen has to have room for each language in the default window, 1280 by 720 points, and for a test language 40% longer than English: a test draws every screen in each and fails on a text that is cut or lies over another. The controller drawings have short labels of their own (`controller.*_short`, `key.arrow_*_short`). The stream bar takes a second row when its buttons need it, and the notices move beneath it.

## Pictures

To see every screen after a change, run the ignored test `pictures` as `crates/app/src/interface_pictures.rs` says; it writes one picture for each, with made-up consoles and games. The pictures of the app's page on Google Play come from the ignored test `listing_pictures`, as [its file](../../packaging/android/listing/store-page.md#pictures) says.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-22 | Added | The design the owner chose (#221). |
| 2026-12-22 | Added | The pressed look ([#242](https://github.com/bizzehdee/seriousx/issues/242)). |
| 2026-12-22 | Added | The controller of the controller buttons view (#232). |
| 2026-12-26 | Added | Languages, and room for longer texts (#243). |
| 2026-12-26 | Added | The cloud on a tile (#237). |
| 2026-12-26 | Added | The headings of a split library (#246). |
| 2026-12-26 | Added | The library's filter panel (#247). |
| 2026-12-26 | Added | The page of a game (#249). |
| 2026-12-26 | Added | The friends, and the tabs on a narrow window (#250). |
| 2026-12-26 | Added | The badge and the bar of an install (#252). |
| 2026-12-26 | Added | The question before an uninstall (#253). |
| 2026-12-26 | Added | The captures, and a fifth tab (#261). |
| 2026-12-27 | Added | The two places of the captures (#266). |
| 2026-12-27 | Added | Where the pictures for Google Play come from (#278). |
| 2026-12-27 | Changed | Words in the picture of the controller shrink to fit their buttons on a phone (#281). |
| 2026-12-28 | Added | The account at the top right, and the list of accounts (#286). |
| 2026-12-30 | Added | The two places of the library, and the tiles of the store (#292). |
| 2026-12-30 | Changed | The price of a game in the store, with badges for a discount and Game Pass (#292). |
