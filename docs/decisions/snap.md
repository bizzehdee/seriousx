# A snap for Ubuntu

Task [#296](https://github.com/bizzehdee/seriousx/issues/296). Tried on 2026-12-30 on the owner's computer: Ubuntu 26.04 with an AMD graphics card, and a snap made from the source of 0.5.1. The store has the snap since 2027-01-02, in the channel `edge`.

## What was tried

`packaging/linux/snap.sh` makes the snap, 87 MB, with strict confinement and the base `core26`. The graphics drivers come from Ubuntu's snap `mesa-2604`. The owner connected the interfaces for controllers and for the keyring by hand, used it, and found that everything runs as well as the `.deb`.

What the system's log and the snap's folder show after that:

- **The sign-in** was in the system's keyring. The fallback file, which is not encrypted, was not made.
- **Blocked by the sandbox:** a mouse's battery, the ID of a controller on Bluetooth, and folders of settings for Vulkan and ALSA that the snap does not need.

## What a user of the store would meet

- **`joystick` is not connected by itself.** Until the store allows it for this snap, a controller does nothing before a command. The store decides on a request in its forum. It has allowed it for Moonlight and other clients of this kind, but in a request of 2026 a reviewer wrote that all of them wait for a discussion inside the store. Since #301 the window says so and gives the command: `snapctl is-connected joystick` ends with 1 when it is not connected, and also when it fails, but then it writes an error.
- **`password-manager-service` will stay unconnected.** It opens every secret of the user's keyring, so the store almost never connects it by itself, and refused Chromium. Without it the sign-in goes to the fallback file, which is not encrypted. The store's reviewers name another way: the portal `org.freedesktop.portal.Secret`, which gives each app a secret of its own, with which the client could encrypt that file. It works through `desktop`, which is connected by itself. It is built since #297, and the snap does not ask for the keyring any more.
- **Shortcuts of games** go to a folder of the snap that the desktop does not read. So the snap should not offer them.
- **The rumble of the triggers over Bluetooth** needs `hidraw`, which the snap does not ask for.

## The Secret portal

Checked with the client in the snap on the same computer, with GNOME, up to 2027-01-02 (#297):

- **It answers** without a question to the user, and without a connection by hand.
- **The secret stays the same** after the client starts again, after an update of the snap, and after the change from a snap made here to the store's. The sign-in stored before could be read each time.

## Not verified

- The portal's secret after a restart of the computer and after a new installation, the portal while the keyring is locked, and the portal on KDE.

- Shortcuts of games and the rumble of the triggers: the owner did not name them.
- Graphics cards of NVIDIA and Intel, the decoder on the processor, and Ubuntu 24.04.

## Sources

Read on 2026-12-30, in the store's forum: [Moonlight's request](https://forum.snapcraft.io/t/9532), [a request for `joystick` that waits](https://forum.snapcraft.io/t/50289), and [a reviewer on the keyring and Chromium](https://forum.snapcraft.io/t/53047).
