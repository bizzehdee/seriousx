# Integrations

Microsoft does not document the Xbox streaming API. Take every endpoint, header and message format from the projects in [References](references.md), not from this document.

| System | Used for |
|---|---|
| Microsoft identity platform | Device code request, sign-in polling, token refresh. |
| Xbox authentication services | The token chain from the Microsoft access token to the XSTS token, and the exchange for the streaming token. |
| Xbox web APIs | The console list. |
| Xbox Live console command service | Turning a console off, with the XSTS token for the Xbox web APIs ([record](decisions/console-power.md), #211). |
| xHome streaming service | Session start, session state, MSAL token delivery, SDP and ICE exchange, keepalive. |
| Xbox console | WebRTC peer. Video, audio and data channels travel directly between the console and the client. |
| Operating system credential store | Storage of the refresh token: Secret Service on Linux, Credential Manager on Windows. |

The flows are described in [Authentication](authentication.md) and [Protocol](protocol.md).

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-20 | Added | The console command service, which turns a console off (#211). |
| 2026-12-10 | Created | The six external systems the client uses, taken from the owner's handover. |
