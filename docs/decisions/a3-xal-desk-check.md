# A3 desk check: what `xal` 0.1.3 covers

Checked on 2026-12-10, without any live request. The live check of A1 to A3 is task T12.

Assumption A3 in [Risks](../risks.md): "`xal` covers the token chain up to the XSTS token on the current Xbox services."

## The crate

| Fact | Value | Evidence |
|---|---|---|
| Latest release | 0.1.3, published 2024-12-15 | `cargo info xal`, crates.io versions API |
| Licence | MIT, compatible with `GPL-3.0-or-later` | crate manifest |
| Repository | `OpenXbox/xal-rs`, not archived, last push 2026-08-12 | GitHub API |
| Unreleased changes | Two fixes to `auth_titlehub` (2025-01-14) and one lint clean-up (2026-08-11) | repository commit list |
| Advisories against `xal` itself | None | OSV query |

## Coverage of the reference chain

The reference is the device code chain of `xal-node`. Its requests are in [the extract](../../research/extracts/xal-node-sign-in-requests.md).

| Step | Reference | `xal` 0.1.3 | Covered |
|---|---|---|---|
| Device code request and poll | `login.microsoftonline.com/consumers/oauth2/v2.0` | `initiate_device_code_auth` and `poll_device_code_auth`, fixed to `login.live.com/oauth20_connect.srf` and `oauth20_token.srf`. The URLs are constants and cannot be configured. | Not as the reference does it |
| Refresh | The same `login.microsoftonline.com` token URL | `refresh_token`, fixed to `login.live.com/oauth20_token.srf` | Not as the reference does it |
| Xbox user token | `user.auth.xboxlive.com/user/authenticate`, ticket prefix `d=` | `get_user_token` with `AccessTokenPrefix::D` | Yes |
| XSTS token | `xsts.auth.xboxlive.com/xsts/authorize`, relying party passed in | `get_xsts_token` with no device token and no title token | Yes |
| Streaming token | `xhome.gssv-play-prod.xboxlive.com/v2/login/user` | Nothing | No |
| MSAL token | `login.live.com/oauth20_token.srf` with a special scope | `refresh_token_for_scope` uses that URL | Likely, not verified |

**Result.** A3 holds for the two Xbox steps (user token and XSTS token). It does not hold for the Microsoft steps as the reference performs them: `xal` talks to the `login.live.com` endpoints only. Whether the reference client ID works on those endpoints is not known and needs a live sign-in.

The parts of `xal` that the device code chain does not use are most of the crate: the SISU flows, the device and title tokens, and request signing.

## Dependency tree

`xal` 0.1.3 brings 160 crates (`cargo tree` on a project with only `xal`). It pins an HTTP stack that is two major versions old:

| Crate in the `xal` tree | Latest release |
|---|---|
| `reqwest` 0.11.27 | 0.13.5 |
| `oauth2` 4.4.2 | 5.0.0 |
| `hyper` 0.14.32, `http` 0.2.12, `h2` 0.3.27 | newer major lines |
| `rustls` 0.21.12 | 0.23 line |
| `native-tls` 0.2.18 | needs OpenSSL development files to build on Linux |

A client that also uses a current `reqwest` for its own requests would build two HTTP stacks.

## Advisories

OSV query of 2026-12-10, archived at `research/sources/osv-xal-0.1.3-tree-2026-12-10.json`:

| Crate in the `xal` tree | Advisory | Summary | Fixed in |
|---|---|---|---|
| `h2` 0.3.27 | RUSTSEC-2026-0258 | Unbounded empty DATA frames | 0.4.16 only |
| `rustls` 0.21.12 | RUSTSEC-2026-0346 | `Debug` output of client session values exposes TLS secrets | 0.23.46 only |
| `rustls` 0.21.12 | RUSTSEC-2026-0349 | An unauthenticated ServerHello can downgrade later connections to classical key exchange | 0.23.46 only |
| `rustls` 0.21.12 | GHSA-h2v8-394m-p7vv | Certificate decompression can allocate up to 1 GiB before authentication | 0.23.46 only |
| `chrono` 0.4.45 | RUSTSEC-2026-0543 | The crate is unmaintained | none |

No fix exists on the `h2` 0.3 line or the `rustls` 0.21 line. A project that depends on `xal` 0.1.3 cannot move to the fixed versions, because `xal` pins `reqwest` 0.11. Whether `xal` reaches the affected code of each advisory was not analysed.

## Options for the owner

1. **Port the requests, without `xal`.** The chain is seven HTTP requests. The client sends them with a current `reqwest`. This drops `xal` from [Stack](../stack.md) and removes the old HTTP stack and its advisories. It is the fallback that A3 names ("port the missing steps from `xal-node`"), applied to every step.
2. **`xal` for the two Xbox steps, own requests for the rest.** This follows the plan's stack. It keeps the 160 crates and the advisories for two requests.
3. **`xal` for the device code flow as well.** This depends on the reference client ID working on `login.live.com`, which is not verified.

## Decision

Decided by the owner on 2026-12-10: option 1. The client does not use `xal`. The `auth` crate sends all seven requests itself, ported from `xal-node`, with a `NOTICE` entry for each ported piece.

Assumption A3 no longer applies. Assumptions A1 and A2 are still open until the live sign-in of task T12.
