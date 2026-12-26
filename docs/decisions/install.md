# Installing and uninstalling a game on a console

Task [#251](https://github.com/bizzehdee/seriousx/issues/251). Tried on 2026-12-26 on the owner's console, with the owner's OK for each command, by a temporary program that was removed. One small game that the account owns was installed and then uninstalled.

## The questions

Can this client install a game on a console, uninstall one, and show how far an install is? The commands were known only from other projects' code, and [StreamCloud](https://github.com/RepGraphics/streamcloud/pull/143) says that it did not try them on a console.

## Answers

| Question | Answer |
|---|---|
| Install | **Works**, also on a console in standby |
| Progress | **Works**, in bytes |
| Uninstall | **Works** |

All on `xccs.xboxlive.com`, with the web token and the headers that the library's list uses, contract 4 unless named.

## Install

`POST /commands`, type `Shell`, command `InstallPackages`, parameters `[{"bigCatIdList": "<product ID>"}]`. The answer is 200 with `status.errorCode` "OK" and an `opId`.

`GET /opStatus`, contract 3, with the headers `x-xbl-opId` and `x-xbl-deviceId`, went from `operationStatus` "Pending" to "Succeeded" within 5 seconds. While it is pending, `succeeded` is false, so only the status tells. It says that the console took the command, not that the game is installed.

## Progress

- `GET /consoles/{id}/installQueue`: `bigCatIds` has the product until the console starts on it, here for up to 17 seconds, and `queueStatus` goes from "Pending" to "Success". It was also "Pending" with an empty queue before any install, so it means nothing by itself.
- `GET /consoles/{id}/installEvents`: `installEvents[]` with `eventType`, `transferState`, `streamedBytes`, `totalBytes`, `streamedReadyToPlayBytes`, `readyToPlayBytes`, `hResult`, `oneStoreProductId`, `titleId`, `productName`, `instanceId` and `eventTime`. The percentage is `streamedBytes` of `totalBytes`.
- It is "InstallProgress" with "Running" while the game downloads, and "InstallCompleted" with "Complete" at the end. The game was in the installed list by then.
- The completed event stays, also just after the game was uninstalled. The installed list says what is installed, not the events.

In standby the download began fast, and then fell to about 0.3 MB/s. After the owner turned the console on it reached about 100 MB/s. That was seen once, so standby is the likely reason, not a proven one.

## Uninstall

The same request with `UninstallPackage` and `[{"instanceId": "{<storageDeviceId>}#{<uniqueId>}"}]`. The status was "Succeeded", and the game gone from the installed list, within 5 seconds.

The entries of the installed list have no `instanceId`. It is made from the entry's `storageDeviceId` and `uniqueId`, **with braces round both**, as the install events give it. StreamCloud has none round the second. Its form was not tried.

## What can be installed

- **Owned games.** `POST collections.mp.microsoft.com/v8.0/collections/b2bLicensePreview`, with a token for `http://licensing.xboxlive.com`, answers 200, in pages with a `continuationToken`. It has PC games too, so the catalogue has to say which are for a console.
- **Game Pass.** `GET contentaccess.exp.xboxservices.com/all/v1?market=&offering=`, with a token for `http://mp.microsoft.com/` and an `MS-CV` header, answers 200 with a binary list. It was not decoded.
- **Drives.** `GET /lists/devices?includeStorageDevices=true` has each console's drives, with the free space and which is the default. `GET /lists/storageDevices?deviceId=` answered with an empty list.

## Decision

- All three can be built. Whether to build them is the owner's choice.
- Send a command once. A missing status is no reason to send it again.
- Read the installed list again just before an uninstall, and ask the user first, as it deletes the game.
- Tell the user that a download can be slow while the console is in standby.

## Not settled

- What happens with a game that the account does not own, with too little space, or with the console off.
- Whether a paused or failed install has other states in the events.
- How to cancel an install or choose the drive. No request for either was found.
- Whether an uninstall leaves the game's saved data on the console.
- The Game Pass list's format.
