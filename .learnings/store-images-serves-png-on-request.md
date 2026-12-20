# Microsoft's store image server sends PNG on request, and only over HTTPS

Established: 2026-12-20, from one request for a public image while building the library's art (#212). Record: [My library](../docs/decisions/library.md).

- TitleHub's `image` decoration gives art URLs on `store-images.s-microsoft.com`, written with `http://`. That form answered HTTP 500 (a HEAD and a GET); the same path over `https://` answered.
- With no query the server sends the original JPEG (272 KB for the box art tried). `?w=300&h=300` sends a 300×300 JPEG. Adding `format=png` sends a 300×300 8-bit RGBA PNG of about 40 KB, so the `png` crate decodes the art and no JPEG decoder is needed.
- `format=png` without a size sends the full picture as PNG, 6 MB for the one tried: always ask for a size.
- So the client takes only the URL's path, on that exact host, and sends its own query over HTTPS (`game_art.rs`). Whether the server keeps answering `format=png` is unverified beyond that day.
