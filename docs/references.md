# References

| Project | Use |
|---|---|
| [`unknownskl/xbox-xcloud-player`](https://github.com/unknownskl/xbox-xcloud-player) | Source of truth for signalling, data channels and input packets. MIT licence. |
| [`unknownskl/xal-node`](https://github.com/unknownskl/xal-node) | Source of truth for the streaming token and the MSAL token. MIT licence. [API documentation](https://unknownskl.github.io/xal-node/docs/api). |
| [`unknownskl/greenlight`](https://github.com/unknownskl/greenlight) | A working client that uses both libraries. Use it to compare behaviour. |
| [`OpenXbox/xal-rs`](https://github.com/OpenXbox/xal-rs) | The `xal` crate. [Documentation](https://docs.rs/xal). |
| [`OpenXbox/xcloud-rs`](https://github.com/OpenXbox/xcloud-rs) | Rust experiments with the streaming API and a WebRTC test client. Last updated in August 2025. Reference only. |
| [`OpenXbox/xbox-webapi-python`](https://github.com/OpenXbox/xbox-webapi-python) | Source for Xbox Live's title service (TitleHub): its requests, headers and answers. MIT licence. Reference only. |
| [`nafields/stratix`](https://github.com/nafields/stratix) | Native Swift client for tvOS. It shows that a client without a browser runtime works. |
| [`str0m`](https://docs.rs/crate/str0m/latest) | Transport crate. |
| [`gpu-video`](https://docs.rs/crate/gpu-video/latest) | First decoder crate. |
| [`cros-codecs`](https://docs.rs/crate/cros-codecs/latest) | Future libva decoder on Linux. |
| Microsoft's store catalogue and the Game Pass catalogue | The search and the prices of the store. Microsoft documents neither: the [record](decisions/store.md) has the requests and answers, seen on 2026-12-30. |

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-30 | Added | The two catalogues behind the store (#289). |
| 2026-12-10 | Changed | Added `xbox-webapi-python` as the source for TitleHub (T113). |
| 2026-12-10 | Created | The nine reference projects from the owner's handover. |
