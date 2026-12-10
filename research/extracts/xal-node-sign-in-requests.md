# xal-node: the requests of the device code sign-in chain

Source: `research/sources/xal-node-c59ae43b/src/msal.ts` and `src/lib/tokens/*.ts`, commit `c59ae43b`, retrieved 2026-12-10. MIT licence.

Written for tasks T7 to T10 and T16 to T19. `xal-node` has a second chain in `src/xal.ts` (SISU, with device and title tokens and signed requests). The device code flow does not use it.

The reference client ID is the value of `_clientId` in the archived `src/msal.ts`, line 31. Every request below that has a `client_id` sends this value. The value is not repeated here: the owner decided that the repository's own files hold no client ID.

Scope string used for sign-in and refresh: `xboxlive.signin openid profile offline_access`.

## 1. Device code request

- `POST https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode`
- Header: `Content-Type: application/x-www-form-urlencoded`
- Body: `client_id`, `scope` (the scope string above).
- Response fields: `user_code`, `device_code`, `verification_uri`, `expires_in`, `interval`, `message`.

## 2. Device code poll

- `POST https://login.microsoftonline.com/consumers/oauth2/v2.0/token`
- Header: `Content-Type: application/x-www-form-urlencoded`
- Body: `grant_type=urn:ietf:params:oauth:grant-type:device_code`, `client_id`, `device_code`.
- Response fields on success: `access_token`, `expires_in`, `ext_expires_in`, `id_token`, `refresh_token`, `scope`, `token_type`.
- The reference retries every 1000 ms after any error, for at most 900 seconds. It does not read `interval` and does not read the error code in the response.

## 3. Refresh

- `POST https://login.microsoftonline.com/consumers/oauth2/v2.0/token`
- Headers: `Content-Type: application/x-www-form-urlencoded`, `Cache-Control: no-store, must-revalidate, no-cache`
- Body: `client_id`, `grant_type=refresh_token`, `refresh_token`, `scope` (the scope string above).
- Response fields: the same as request 2.
- The reference treats HTTP 400 as "the refresh token is invalid, sign in again".
- The reference refreshes when the access token has 60 seconds or less left.

## 4. Xbox user token

- `POST https://user.auth.xboxlive.com/user/authenticate`
- Headers: `x-xbl-contract-version: 1`, `Cache-Control: no-cache`, `Content-Type: application/json`, `Origin: https://www.xbox.com`, `Referer: https://www.xbox.com/`
- JSON body:
  ```json
  {
    "Properties": { "AuthMethod": "RPS", "RpsTicket": "d=<access_token>", "SiteName": "user.auth.xboxlive.com" },
    "RelyingParty": "http://auth.xboxlive.com",
    "TokenType": "JWT"
  }
  ```
- Response fields: `IssueInstant`, `NotAfter`, `Token`, `DisplayClaims.xui[0].uhs`.
- Valid until `NotAfter`.

## 5. XSTS token

- `POST https://xsts.auth.xboxlive.com/xsts/authorize`
- Headers: `x-xbl-contract-version: 1`, `Cache-Control: no-cache`, `Content-Type: application/json`, `Origin: https://www.xbox.com`, `Referer: https://www.xbox.com/`, `Accept: */*`, `ms-cv: 0`, and a desktop Chrome `User-Agent` string.
- JSON body:
  ```json
  {
    "Properties": { "SandboxId": "RETAIL", "UserTokens": ["<Token from request 4>"] },
    "RelyingParty": "<relying party>",
    "TokenType": "JWT"
  }
  ```
- Relying parties: `http://xboxlive.com` gives the web token. `http://gssv.xboxlive.com/` gives the token that request 6 exchanges.
- Response fields: the same as request 4. Valid until `NotAfter`.

## 6. Streaming token (xHome)

- `POST https://xhome.gssv-play-prod.xboxlive.com/v2/login/user`
- Headers: `Content-Type: application/json`, `Cache-Control: no-store, must-revalidate, no-cache`, `x-gssv-client: XboxComBrowser`
- JSON body: `{ "token": "<Token from request 5 with the gssv relying party>", "offeringId": "xhome" }`
- Response fields: `gsToken`, `tokenType`, `durationInSeconds`, `market`, `offeringSettings.regions[]` (`name`, `baseUri`, `networkTestHostname`, `isDefault`, `fallbackPriority`), `offeringSettings.clientCloudSettings.Environments[]`.
- Valid for `durationInSeconds` from the time the response arrives.

## 7. MSAL token

- `POST https://login.live.com/oauth20_token.srf`
- Header: `Content-Type: application/x-www-form-urlencoded`
- Body: `client_id`, `scope=service::http://Passport.NET/purpose::PURPOSE_XBOX_CLOUD_CONSOLE_TRANSFER_TOKEN`, `grant_type=refresh_token`, `refresh_token`.
- Response fields read: `access_token` (the reference names it `lpt`), `refresh_token`, `user_id`.
- The reference refreshes the user token (request 3) first when it is close to expiry.

## Not shown by the source

- Whether Microsoft requires the `Origin`, `Referer`, `ms-cv` and `User-Agent` headers, or the reference sends them by habit.
- The lifetime of the MSAL token. The owner's handover states "within 15 minutes"; the reference does not read an expiry.
