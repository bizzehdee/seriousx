# Searching the store, and buying in the browser

Task [#289](https://github.com/bizzehdee/seriousx/issues/289). Tried on 2026-12-30 with requests that had no token and nothing about the user, only general search words and public product IDs.

## The questions

Can this client search the Xbox store and show prices? How should it hand a purchase over to the browser?

## Answers

| Question | Answer |
|---|---|
| Search | **Works** without a sign-in, on the store catalogue that the client already asks for art |
| Price and sale | **Works**, from the Game Pass catalogue that the client already asks, in the country's money and already written out |
| Which games are for a console, and which are in Game Pass | In the same answer as the price |
| Buying | In the browser, at `https://www.xbox.com/games/store/x/<product ID>` |
| Android | **Not there:** Google Play's rules speak against the link |

A search on 2026-12-30 found no documented Microsoft API that lets another client search the store or ask its prices. The documented store APIs are for a publisher's own products. So each request below can change without notice. The client already depends on both services.

## Search

Two services were tried.

| | The store catalogue's suggestions | The Xbox website's search |
|---|---|---|
| Request | `GET https://displaycatalog.mp.microsoft.com/v7.0/productFamilies/autosuggest` | `POST https://emerald.xboxservices.com/xboxcomfd/search/games?locale=<language>-<country>` |
| Host | Asked already, for art | New to the client |
| Made for | The version is in the address, and other projects use it too | The website alone, which can change it with any release |
| Most results | 10, whatever was asked for | 25 |
| "civilization" | 9 add-ons, and not one game | 22 products, most of them games of the series |

**The store catalogue is chosen.** The website finds more, but the owner is reluctant to depend on what a website uses, as it can change much faster. No page of the website is read either.

- The query is `query`, `market=<country>`, `languages=<tag>`, `productFamilyNames=Games` and `platformdependencyname=windows.xbox`, which leaves out what is not for a console. An answer was about 4 KB.
- The products are in `Results[].Products[]`, with `ProductId`, `Title` and `Type`: "Game", or "Durable" and "Consumable" for add-ons.
- **Add-ons lead to their games.** `GET /v7.0/products?bigIds=<IDs>` gives each add-on's `MarketProperties[].RelatedProducts[]`, and the entry whose `RelationshipType` is `addOnParent` is its game. That found the game for "civilization" and "fifa". It can also find a game with an add-on named after another. The answer was 306 KB for 9 add-ons, and a smaller set of fields (`Browse`) lacks the relations.
- A name is found from its start, and from the start of some words: "witcher" finds nothing, and "the witcher" 3 games. "last of us" and misspelt words find nothing.
- An unknown country gives an empty answer, not an error.

## Price

`POST https://catalog.gamepass.com/v3/products?market=<country>&language=<tag>&hydration=RemoteHighSapphire0`, which gives the client names and art today ([record](cloud-gaming.md)), also has for each product:

- `AnonymousPrice`: `MSRP` and `SalePrice`, each null or with `formattedValue` ("£54.99", "69,99 €"), `value` and `currencyCode`. `SalePrice` is null without a sale. Both are null for a game that is no longer sold. A free game has an `MSRP` of 0.
- `PassMetadataByPassProductId`: the Game Pass plans that have the game, by the plans' product IDs. It was empty for a game that left Game Pass. `CFQ7TTC0KGQ8` was there only for games that play on a PC, so it is taken for the PC plan. No other plan is told from another.
- `AvailablePlatforms`, as today.

The price is the one for anybody. A lower price for the user's own Game Pass plan is on the store's page only.

For 7 products the prices agreed with those of `displaycatalog.mp.microsoft.com`, which gives them as numbers only, among up to four offers for each product.

## Buying

- The address without a language led to the page in the language of the visitor's country. A product that does not exist gave 404.
- No public way for another client to buy was looked for or used. The owner decided that the purchase is on Microsoft's own page: the client never sees a payment.
- The browser has its own sign-in. It can be another account than the client's, and the client cannot tell. So the client names its account before the user leaves.
- A game bought in the browser is in the list of owned games ([record](install.md)) when that is asked for again. How soon is not known.

## Google Play

Read on 2026-12-30: [Payments](https://support.google.com/googleplay/android-developer/answer/9858738) and [Understanding Google Play's Payments policy](https://support.google.com/googleplay/android-developer/answer/10281818). Neither page has a date.

- An app may not lead its users to another way to pay for digital goods than Google Play's, with a link or a button among others. Exceptions need the developer to join a programme, for some countries only.
- Goods that are used only outside the app are excepted. A game that the app streams is likely not such a good.

So the store is not in the Android app. That is the careful reading, not a ruling by Google.

## Decision

- Search with the store catalogue, only when the user asks for it. When it gives fewer than 10 games, add the games of the add-ons that it gave. When it finds nothing, try once more with "the" before the text.
- Take name, art, price, platforms and Game Pass from the Game Pass catalogue, in one request for all that was found.
- Keep both requests behind one type, so that a service that changes is replaced in one place. When either fails, say so, and offer the store's page in the browser.
- Show a game that is not sold, or whose price is missing, as such, and never as free.
- The country comes from the system's region, can be set, and shows beside the prices, as a system's region is often not the account's country.
- Open the store's page in the browser. Make the address from the product ID alone, after checking its form.
- What the user searches for goes to Microsoft without a token. It is never logged and never kept.

## Not settled

- Whether the services limit how often they are asked.
- Which plan each other ID of `PassMetadataByPassProductId` is.
- How soon a purchase shows among the owned games.
