# The request to the Snap Store

For the owner to post in the [forum](https://forum.snapcraft.io/c/privileged-interfaces/27), once the first snap is in the store (#296).

**Title:** Auto-connect request: joystick for seriousx

**Text:**

Hi,

I'd like to request auto-connection of the joystick interface for my snap, seriousx.

- **name:** seriousx
- **description:** An open source Xbox Remote Play client. It streams games from your own Xbox console to your PC.
- **snapcraft:** https://github.com/bizzehdee/seriousx/blob/main/packaging/linux/snap/snapcraft.yaml
- **upstream:** https://github.com/bizzehdee/seriousx
- **upstream-relation:** I'm the author and maintainer.
- **interfaces:**
  - **joystick**
    - **request-type:** auto-connection
    - **reasoning:** Nearly everyone will play with a gamepad. Without the connection a controller does nothing. The snap only reads gamepads and sends rumble to them.

It's the same kind of app as Moonlight, which was given this in https://forum.snapcraft.io/t/joystick-auto-connection-request-for-moonlight/9532.

Thanks!
