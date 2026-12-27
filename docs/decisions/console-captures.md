# Screenshots and clips that the console made

Task [#264](https://github.com/bizzehdee/seriousx/issues/264), a spike: research and a read-only try on 2026-12-27 with the owner's account and word. Nothing of the captures themselves is written here, not even how many there are. The sources are in [the research index](../../research/index.md).

## The question

Whether the client can list the screenshots and clips that the console uploaded to Xbox Live, and save them on the computer, with the web token that it already holds.

## Recommendation

It can, and it is worth building, on `mediahub.xboxlive.com`. A capture saves with one listing and one plain download. How a long list is paged is the one open question, and the feature has to settle it.

## The services

All three answered with the web token.

| Service | Request | Contract | Answer |
|---|---|---|---|
| Media hub | `POST https://mediahub.xboxlive.com/screenshots/search` and `/gameclips/search`, with `{"query": "OwnerXuid eq <XUID>", "max": 100, "skip": 0}` | 3 | `values[]` |
| Clips, older | `GET https://gameclipsmetadata.xboxlive.com/users/me/clips?skipItems=0&maxItems=5` | 1 | `gameClips[]`, `pagingInfo` |
| Screenshots, older | `GET https://screenshotsmetadata.xboxlive.com/users/me/screenshots?skipItems=0&maxItems=5` | 5 | `screenshots[]`, `pagingInfo` |

The media hub is the one that newer projects use, and one shape serves both kinds, so the older two were not looked at further. The listing took 0.2 to 0.7 s.

## What an entry has

- Both: `contentId`, `titleId`, `titleName`, `resolutionWidth`, `resolutionHeight`, `contentState` ("Published"), `expirationDate`, `localId`, `uploadDeviceType` and `contentLocators[]`.
- A screenshot: `captureDate` and `dateUploaded`. A clip: `durationInSeconds`, `frameRate`, `uploadDate` and `contentSegments[]`.
- `contentLocators[]` has `locatorType` and `uri`. `Download` has a `fileSize` too, and every entry had one. `Thumbnail_Small` and `Thumbnail_Large` are pictures. Some screenshots have a `Download_HDR`.

## The files

One screenshot and one clip, the smallest of each, were downloaded, checked and deleted.

| | Screenshot | Clip |
|---|---|---|
| Host | `screenshotscontent-d<number>.media.xboxlive.com` | `gameclipscontent-d<number>.media.xboxlive.com` |
| Type sent | `application/octet-stream` | `video/mp4` |
| File | PNG, 1920 by 1080, 8-bit RGB | MP4, H.264 1280 by 720 at 30 a second, and AAC sound |
| Size | 1.2 MB in 1.2 s, as `fileSize` said | 21 MB in 3.2 s, as `fileSize` said |

- The address needs no token, and is signed in its query. A clip's says when it ends, one hour after the listing; a screenshot's does not say.
- Both hosts take ranges, so a download can go on after a break.
- The small thumbnails were 0.3 to 0.4 MB, sent as `application/octet-stream`.

## What a feature needs

- **The addresses are secrets.** Anyone who has one can read the file until it ends, so they are never logged, kept on disk or shown. The client asks for the list again when one has ended.
- **Only the two hosts above, over HTTPS**, with no token, and no redirect to another host.
- **A file is written as it arrives,** with a limit on its size, and under a name of the client's own: `titleName` is the service's text.
- The names of the games and the days say what the user plays: in memory only.

## Found while it was built

- Two captures can have the same `captureDate`, so a file's name has the first eight characters of the `contentId` too ([#266](https://github.com/bizzehdee/seriousx/issues/266)).
- The small thumbnails are PNG with 8-bit RGBA, 754 by 424, from hosts with `-t<number>` in place of `-d<number>`. The large ones were the same.

## Not known

- **Paging.** With `max` 1 and `skip` 1 the service still gave everything, and no `continuationToken`. Another project sends one, so it may come only with a longer list than this account has. The older services have a `pagingInfo` for certain.
- What `expirationDate` means for a capture: most likely the day that Xbox Live deletes it.
- Whether a capture that is only on the console, and was not uploaded, shows. It is taken not to.
- Clips of 1080p or 4K, and HDR files.
- Rate limits.
