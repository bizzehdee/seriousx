# Integrations

Microsoft does not document the Xbox streaming API. Take every endpoint, header and message format from the projects in [References](references.md), not from this document.

| System | Used for |
|---|---|
| Microsoft identity platform | Device code request, sign-in polling, token refresh. |
| Xbox authentication services | The token chain from the Microsoft access token to the XSTS token, and the exchange for the streaming token. |
| Xbox web APIs | The console list. |
| Xbox Live console command service | Turning a console off, and on ([record](decisions/console-power.md), #211, #263); the games installed on a console, and launching one ([record](decisions/library.md), #212); installing one, how far the console's downloads are, and uninstalling one ([record](decisions/install.md), #252, #253); the console's drives (#255). With the XSTS token for the Xbox web APIs. |
| Xbox Live title service (TitleHub) | The name of the running game, for the window title ([record](decisions/m7-title-name.md), T113); the URLs of the library's art ([record](decisions/library.md), #212). With the XSTS token for the Xbox web APIs. |
| Microsoft store image server | The library's art, as a PNG of 300 by 300 pixels, fetched over HTTPS with no token, only from `store-images.s-microsoft.com` ([record](decisions/library.md), #212). |
| Microsoft store catalogue | The URLs of the library's art for the games that TitleHub has none for, by store product ID, with no token, from `displaycatalog.mp.microsoft.com` ([record](decisions/library.md), #240). Also the search of the store: the text that the user typed, the country and the language, and then the IDs of add-ons, for their games, only when the user starts a search ([record](decisions/store.md), #290). |
| xHome streaming service | Session start, session state, MSAL token delivery, SDP and ICE exchange, keepalive. |
| Xbox Cloud Gaming streaming service | A streaming token of its own, from the XSTS token for the streaming service, and the sessions of cloud games, with the requests of a console session; the games that the account may play, and the 25 played last ([record](decisions/cloud-gaming.md), #234, #236). Used by "My library", `seriousx cloud` and `seriousx play --cloud`. |
| Game Pass catalogue | The English names of the cloud games that the account may play, and the paths of their art, and for the library's filter the genres, players and consoles of those and of the installed games (#247), 50 product IDs at a time, with no token and nothing about the user, from `catalog.gamepass.com` ([record](decisions/cloud-gaming.md), #236). Also the prices, the Game Pass plans and the names of the games that a search of the store found, for a country and a language ([record](decisions/store.md), #290). |
| Xbox Live achievements, statistics and title services | The achievements, the time played, and when a game was last played, for the page of a game, with the web token ([record](decisions/game-details.md), #249). A busy service is asked once more after the wait it names, up to 20 seconds. |
| Microsoft Store collections | The games that the account owns, each time the library opens, from `collections.mp.microsoft.com`, with an XSTS token for `http://licensing.xboxlive.com`. Read only ([record](decisions/install.md), #252). The Game Pass catalogue names them and says which are for a console. |
| Xbox Live captures service (Media hub) | The screenshots and clips that the user's consoles uploaded, for the "Captures" tab ([record](decisions/console-captures.md), #266): two requests when its place "Xbox Live" is chosen, and one before each download, with the web token. The files and their pictures come from the hosts `screenshotscontent-…` and `gameclipscontent-…` of `media.xboxlive.com`, over HTTPS, without a token; any other host is refused, and no redirect is followed. |
| Xbox Live friends service (PeopleHub) | The user's friends and their presence, for the "Friends" tab, with the web token: one request when the tab shows and then once a minute ([record](decisions/friends.md), #250). |
| Xbox Live image server | The achievements' icons and the friends' pictures, from `images-eds-ssl.xboxlive.com`, over HTTPS with no token (#249). |
| GitHub | The latest release of the client, from `api.github.com`, once at a start, and only when the user turned the check on. No token, account, version or ID is sent; the user agent, which GitHub requires, is `seriousx` (#218). |
| Xbox console | WebRTC peer. Video, audio and data channels travel directly between the console and the client. |
| Operating system credential store | Storage of the refresh token: Secret Service on Linux, Credential Manager on Windows. |

The flows are described in [Authentication](authentication.md) and [Protocol](protocol.md).

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-30 | Changed | The two catalogues are also asked for the search of the store and its prices (#290). |
| 2026-12-27 | Added | The captures of the user's consoles (#266). |
| 2026-12-26 | Changed | The console command service also turns a console on (#263). |
| 2026-12-26 | Changed | The achievements service is also asked in a session, once a minute when the user wants a notice (#260). |
| 2026-12-26 | Changed | TitleHub and the statistics service are also asked about all of the library's games, for its order (#259). |
| 2026-12-26 | Changed | The console's downloads and the friends are also asked for, more slowly, for notifications (#258). |
| 2026-12-26 | Changed | The console command service also gives the console's drives (#255). |
| 2026-12-26 | Added | GitHub, for the latest release (#218). |
| 2026-12-26 | Changed | The console command service also uninstalls a game (#253). |
| 2026-12-26 | Added | The store's collections, and installs through the console command service (#252). |
| 2026-12-26 | Added | Xbox Live's friends service (#250). |
| 2026-12-26 | Added | Xbox Live's achievements, statistics and images, for the page of a game (#249). |
| 2026-12-26 | Changed | The Game Pass catalogue also gives the details that the library's filter uses (#247). |
| 2026-12-26 | Changed | The Game Pass catalogue also names the art of the cloud's games (#237). |
| 2026-12-26 | Changed | The Game Pass catalogue names the cloud's games, and Xbox Cloud Gaming lists them (#236). |
| 2026-12-26 | Changed | What the client asks Xbox Cloud Gaming for (#234). |
| 2026-12-26 | Added | The cloud streaming service and the Game Pass catalogue, checked by a probe and not used yet (#233). |
| 2026-12-22 | Added | The store catalogue, for the art that TitleHub does not have (#240). |
| 2026-12-20 | Added | TitleHub, which was used since T113 and not listed, and the store image server, for the library's art (#212). |
| 2026-12-20 | Changed | The console command service also lists a console's games and launches one (#212). |
| 2026-12-20 | Added | The console command service, which turns a console off (#211). |
| 2026-12-10 | Created | The six external systems the client uses, taken from the owner's handover. |
