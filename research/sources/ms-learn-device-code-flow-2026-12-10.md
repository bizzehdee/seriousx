# Microsoft identity platform and the OAuth 2.0 device authorization grant flow (excerpt)

Origin: <https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code>
Retrieved: 2026-12-10, through the Microsoft Learn documentation tool.
This file holds the parts of the page that the device code task (T8) uses. Tables are copied; prose is shortened.

## Device authorization request

`POST https://login.microsoftonline.com/{tenant}/oauth2/v2.0/devicecode`, `Content-Type: application/x-www-form-urlencoded`, parameters `client_id` and `scope` (space-separated). `tenant` can be `/common`, `/consumers` or `/organizations`.

The page states that the user has 15 minutes to sign in from the moment the request is sent, and that this is the default value of `expires_in`.

## Device authorization response

| Parameter | Format | Description |
| --- | --- | --- |
| `device_code` | String | A long string used to verify the session between the client and the authorization server. |
| `user_code` | String | A short string shown to the user. |
| `verification_uri` | URI | The URI the user should go to with the `user_code` in order to sign in. |
| `expires_in` | int | The number of seconds before the `device_code` and `user_code` expire. |
| `interval` | int | The number of seconds the client should wait between polling requests. |
| `message` | String | A human-readable string with instructions for the user. |

The page states that `verification_uri_complete` is not included or supported.

## Token request while the user signs in

`POST https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token`, form parameters `grant_type=urn:ietf:params:oauth:grant-type:device_code`, `client_id`, `device_code`.

## Expected errors

| Error | Description | Client action |
| --- | --- | --- |
| `authorization_pending` | The user hasn't finished authenticating, but hasn't canceled the flow. | Repeat the request after at least `interval` seconds. |
| `authorization_declined` | The end user denied the authorization request. | Stop polling and revert to an unauthenticated state. |
| `bad_verification_code` | The `device_code` sent to the `/token` endpoint wasn't recognized. | Verify that the client is sending the correct `device_code` in the request. |
| `expired_token` | Value of `expires_in` has been exceeded and authentication is no longer possible with `device_code`. | Stop polling and revert to an unauthenticated state. |

## Successful response

Fields: `token_type` (always `Bearer`), `scope`, `expires_in` (seconds the access token is valid), `access_token`, `id_token` (when `openid` was requested), `refresh_token` (when `offline_access` was requested).

The page warns that a client must not validate or read tokens for an API it does not own, and that tokens for Microsoft accounts may be encrypted or not be JWTs.

## Not on the page

- The HTTP status of the expected errors. RFC 8628 and RFC 6749 use HTTP 400 for them.
- The `slow_down` error of RFC 8628, section 3.5. The client still handles it.
