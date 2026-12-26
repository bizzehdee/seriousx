# Xbox Cloud Gaming writes some product IDs in small letters

Established: 2026-12-26, with `seriousx cloud` on the owner's account (#236).

- **What was seen.** `GET /v2/titles` gives `details.productId` in capitals for most games and in small letters for a few. The Game Pass catalogue (`catalog.gamepass.com`) and the Microsoft store catalogue answer a request with either, but both name the product in capitals in the answer. A lookup of the answer by the ID that was sent then finds nothing, and the game looks as if the catalogue had no name for it.
- **What to do.** Compare product IDs without case, or keep them in capitals: `cloud_titles()` does the latter. With that, the Game Pass catalogue named every game of the list, so no second source of names is needed.
