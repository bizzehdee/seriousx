# A snap for Ubuntu

Task [#296](https://github.com/bizzehdee/seriousx/issues/296). Tried on 2026-12-30 on the owner's computer: Ubuntu 26.04 with an AMD graphics card, and a snap made from the source of 0.5.1. Nothing is published.

## What was tried

`packaging/linux/snap.sh` makes the snap, 87 MB, with strict confinement and the base `core26`. The graphics drivers come from Ubuntu's snap `mesa-2604`. The owner connected the interfaces for controllers and for the keyring by hand, used it, and found that everything runs as well as the `.deb`.

What the system's log and the snap's folder show after that:

- **The sign-in** was in the system's keyring. The fallback file, which is not encrypted, was not made.
- **Blocked by the sandbox:** a mouse's battery, the ID of a controller on Bluetooth, and folders of settings for Vulkan and ALSA that the snap does not need.

## What a user of the store would meet

- **`joystick` and `password-manager-service` are not connected by themselves.** Until the store allows it for this snap, a controller does nothing before a command, and the sign-in goes to the fallback file. The store decides on a request in its forum; it has allowed `joystick` for other clients of this kind.
- **Shortcuts of games** go to a folder of the snap that the desktop does not read. So the snap should not offer them.
- **The rumble of the triggers over Bluetooth** needs `hidraw`, which the snap does not ask for.

## Not verified

- Shortcuts of games and the rumble of the triggers: the owner did not name them.
- Graphics cards of NVIDIA and Intel, the decoder on the processor, and Ubuntu 24.04.
