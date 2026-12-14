# The dashboard is title ID 00000000, which TitleHub does not name

Established: 2026-12-14, from the owner's report in #198.

- On the dashboard, the console's `/streaming/properties/titleinfo` message carries title ID `00000000`.
- TitleHub gives no name for it, so the window title stayed "SeriousX - 00000000".
- `window_title::follow` now shows "Dashboard" for that ID and sends no TitleHub request.
- What TitleHub gives for other system apps is still unchecked ([decision](../docs/decisions/m7-title-name.md)).
