# The ID that uninstalls a game has braces round both parts

Established: 2026-12-26, on the owner's console (#251, [record](../docs/decisions/install.md)).

- **What was seen.** `UninstallPackage` takes an `instanceId`, which the entries of `lists/installedApps` do not have. It is `{<storageDeviceId>}#{<uniqueId>}`, made from two fields of the entry that come without braces. The install events give the same ID ready-made, and an uninstall with it worked. Another project writes the second part without braces; that form was not tried.
- **What to do.** Make the ID from an entry read just before, in the form above. Do not take the events as a list of what is installed: "InstallCompleted" was still there after the uninstall was asked for.
