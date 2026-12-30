# The store's prices and search have traps

Established: 2026-12-30, with requests to the live services (#289, #290).

- The Game Pass catalogue answered 504 for some countries at the first request (Finland, Luxembourg, South Africa) and answered a second one moments later. So the client asks once more after a 5xx.
- `formattedValue` can hold signs that Open Sans lacks (₩, ₹, ₺, ₴, ฿, the wide ￥) and Arabic letters with direction marks. The client replaces such a sign with the currency's code. The system's monospace font has some of them, but not on every computer.
- `displaycatalog`'s `Price` lists up to four offers for a product. Those with `RemediationRequired` are for subscribers, and often say 0: the game is not free.
- An add-on's parent is `addOnParent`, with a small first letter, and only the full set of fields has it.
- `store_search::tests::the_real_store_finds_games` is ignored and asks the live services: run it when the store finds nothing.
