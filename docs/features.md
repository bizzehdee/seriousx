# Features

Milestone labels (M0 to M10) are defined in [Tasks](https://github.com/bizzehdee/seriousx/milestones?state=all).

### Sign-in and sign-out
The user signs in one time with the Microsoft device code flow. Later starts refresh silently. "Sign out" deletes the stored refresh token. Design: [Authentication](authentication.md).
Status: in progress (M1, UI in M7): `seriousx sign-in` and `seriousx sign-out`, and in the window the sign-in screen (T79) and the sign-out control (T82).

### Console list and session start
The client lists the consoles on the account and starts a Remote Play session on the selected console. When the account has more than one console, the user chooses one: in the terminal, or in the console picker of the UI. Design: [Protocol](protocol.md).
Status: planned (M2).

### Video stream
The client receives H.264 video over WebRTC, decodes it on the GPU, and presents each frame immediately. Design: [Architecture](architecture.md).
Status: done (M4): live video shows in the window on Windows and on Linux, decoded on the GPU, with decoder recovery. On Linux it was seen by the owner on 2026-12-10, on the AMD GPU of the target machine.

### Audio stream
The client decodes Opus audio and plays it in sync with the video. When more than 100 ms of sound waits, as after a system sound on Windows stops the output for a moment (B21), the setting "Audio Catch Up" (`[audio] catch_up`, and `--audio-catch-up` of `play`) decides how it catches up: "Drop Late Audio" (`drop`, the default) drops the late sound at once, a short skip; "Speed Up Audio" (`speed-up`) plays it 5 % fast until it is back in sync, a slight rise in pitch for a second or two. It applies from the next session.

The playout holds 40 ms of sound; the output device adds its own buffer after it. On Linux the output asks for periods of 256 frames, 5.3 ms, which cut the device's predicted latency on the target machine from 32 to 16 ms; a device that refuses them gets the system's default ([T156](https://github.com/bizzehdee/seriousx/issues/156)). On Windows the system's default stays.

Status: done on Windows (M5): the console's sound plays on the default output device, 40 ms behind the picture, with clock drift corrected; in sync over the owner's 10-minute run. On Linux the sound played and the owner found it fine in a session of about 6 minutes on 2026-12-10; the 10-minute sync run was not repeated there.

### Gamepad input and rumble
The client sends each gamepad state change to the console on the input data channel and plays rumble that the console sends back. Design: [Protocol](protocol.md).

A controller is a device that the [controller input system](#controller-input-system) takes: one that the system lays out as a gamepad or that SDL's controller database maps, and on Linux only a device with the A button, so a keyboard's control keys, which the system can list as a gamepad, are never followed. Without a setting the client follows the first connected controller, and when it disconnects, the next one. The setting `input_device` names one controller by the name that `seriousx controllers` prints; only that controller's input is sent, and while it is not connected the client sends no gamepad input and waits for it. With two controllers of that name, the first is followed. Each controller's buttons can be remapped in the settings window ([spec](https://github.com/bizzehdee/seriousx/issues/120)): each of the 15 buttons sends one of the console's buttons or nothing, two may send the same, and View with Menu still stands for Guide after the mapping. A mapping belongs to a controller name and is stored in `[buttons."<controller name>"]`, with a key for each button that does not send its own (`x = "y"`, `guide = "none"`); a button is named by what it sends by default.
Status: in progress (M6): gamepad input and rumble work on Windows and on Linux. On Linux, checked by the owner on 2026-12-10, the sticks, buttons and rumble work, with a keyboard plugged in that the system also lists as a gamepad (bug B3, fixed). On both systems the guide button reaches the console only as View and Menu held together (bugs B2 and B4). On Linux, with the `xpad` driver, a pad that SDL's controller database does not map, such as the "Generic X-Box pad", has its X and Y reach the console swapped (bug B8); the owner decided on 2026-12-11 that this stays, and T120's button remapping is the way to set them right. On Linux, an Xbox One-family pad on the `xpad` driver drops a rumble stronger than 100, where `xpad` sends up to 127, so the client scales its rumble into 100 for such a pad ([#192](https://github.com/bizzehdee/seriousx/issues/192)).

### Keyboard and mouse input
The client sends keyboard and mouse input to the console as keyboard and mouse frames, as the console's own input, not as a gamepad ([decision record](decisions/m6-keyboard-mouse.md)). On the dashboard the console acts on keys, including typing into a text field, and ignored the mouse in the one test. A setting chooses the input device: one of the connected controllers, or keyboard and mouse (`input_device = "keyboard and mouse"`, or `--input-device "keyboard and mouse"`); with keyboard and mouse chosen, no controller's input is sent. Every key that has a Windows virtual-key code is sent, except the key press that makes one of the client's actions act (F3 and F11 have no code and are never sent). A click in the window hides the pointer and holds it in the window, and its movement and buttons are sent; the key of letting go of the pointer, Ctrl+Alt by default, lets it go and releases every key held at the console, and its last key is not sent. The wheel is not sent, as in the reference. Without the setting, the client follows the first connected device that has the A button, the Start button and both sticks. Design: [Protocol](protocol.md).
Status: done (M6) for the keyboard, seen by the owner on Linux: arrows, Enter, Escape and typing work on the dashboard, and the controller does nothing while keyboard and mouse are chosen. The mouse works in Microsoft Edge on the console, seen by the owner; the dashboard has no pointer, as with a mouse plugged into the console (bug B6). In a game that supports a mouse it is untested.

### Backend selection and manual override
At startup the client selects one decoder and one renderer from a candidate list. `decoder` and `renderer` in the `[video]` table of `seriousx.toml`, which the settings window sets, override the selection, and `--decoder=<name>` and `--renderer=<name>` override the file. Design: [Architecture](architecture.md).
Status: done (M4, T111): the selection, the options and the file's keys, the `gpu-video` decoder and the renderer for both kinds of picture exist, and the live stream uses them. The renderer `software` (T131) draws on `wgpu`'s software adapter, WARP on Windows and llvmpipe on Linux, and is taken only when named; it needs a decoder that gives pictures in memory, so the settings window refuses it with `gpu-video` ([record](decisions/m9-software-rendering.md)). The decoder `ffmpeg` (T129) decodes on the CPU with the user's installed FFmpeg 4.4 to 9.1: the client loads its libraries at run time, on Windows from the folders of `PATH` and on Linux through the system's library search, and lists the decoder, in the selection and the settings window, only where they load; an FFmpeg built for another processor, such as a 32-bit one on Windows, is refused with a warning in the log that says what to install; FFmpeg is never needed to build the client or shipped with it. Choosing it forces software decoding, and with `software` it gives a stream drawn in software ([record](decisions/m9-ffmpeg-decoder.md)).

### Test-pattern decoder
A decoder that ignores its input and returns moving NV12 frames in system memory. It tests the renderer and backend selection without a console. Design: [Architecture](architecture.md).
Status: done (M4).

### Stream recovery
After a decoder error the client rebuilds the decoder and asks the console for a new keyframe. When the connection to the console is lost after a picture, the client starts a new session on the same console, up to 3 tries, 5, 15 and 30 seconds apart, with "Reconnecting to <console>, try <n> of 3" on the loading screen; a try that fails, or that drops less than 60 seconds after its first picture, uses one, and only a session that stays connected 60 seconds makes the count start again ([spec](https://github.com/bizzehdee/seriousx/issues/96), [B12](https://github.com/bizzehdee/seriousx/issues/175), [B14](https://github.com/bizzehdee/seriousx/issues/177)). After 3 failed tries the picker says so. A session that the user, the streaming service or the console ends is not reconnected; the console ends it, for example, when it is used in person, and the client answers its message as the reference does. Design: [Architecture](architecture.md).
For the recovery test, `seriousx play --force-decoder-error <SECONDS>` (5 to 3600) makes the decoder fail that often from the first picture, as if it could not go on, and recovery answers as for a real failure (T97). It is for tests only, so `--help` does not list it.
Status: in progress: the keyframe request and the decoder recovery exist (M4); reconnect is built (T96); the error messages (T99) and the forced decoder error (T97) are done (M9).

### Latency overlay
An overlay in the stream view shows the delay per stage, from "frame received" to "frame presented", the frames per second, the bitrate of the encoded video that arrived (`bitrate`, in Mbit/s), the size of the last picture (`resolution`), and the sound's buffer. It starts hidden. With `--verbose`, the log gets its figures every 5 seconds, shown or not: the mean and the worst delay of each stage over those 5 seconds, so that a hitch of one frame shows, with the frames per second, the bitrate, the resolution and the sound's buffer and underruns.
Status: done (M4, T141 to T143): drawn with a monospace font of the system, seen by the owner on Windows and on Linux; its key, F3 by default and set in the settings window (T119), hides and shows it. The figures measured on Linux and on Windows are in [the delay record](decisions/m4-delay-per-stage.md). The bitrate, the resolution, the log and the hidden start (T141 to T143) are unverified in a live session.

### User interface
A sign-in screen, a console picker, a stream view with recording and the progress of a session start, a settings window, and sign-out. A loading screen with the logo, the name and a spinner shows until the console's first picture. Every user action of the command-line tool has an equivalent in the UI. Every frontend shows the name "SeriousX".

`seriousx` with no subcommand opens the UI's window. It checks the stored sign-in, showing "Checking the stored sign-in", and then shows the console picker when the stored sign-in works, and the sign-in screen otherwise, with the reason when a stored sign-in no longer works or could not be used. Design: [UI decision record](decisions/m7-ui-structure.md).

When `seriousx` or `seriousx play` cannot run (the window, the GPU, the decoder or renderer, the configuration file), a system message box titled "SeriousX" says why in one sentence and points to `seriousx --verbose` for the details; standard error has the whole error (T99). On Linux the box needs `zenity`. A session start that the streaming service cannot deliver to the console (its code `WNSError`) says that the console may be asleep and unable to wake, and the log names the service's code and message; a stored sign-in that cannot be checked because Microsoft could not be reached says so.

The sign-in screen asks Microsoft for a code as soon as it shows, and shows the web address and the code in large type, with the minutes the code still works. A click on the address opens it in the system's browser, when it is an `https` address; "Copy the code" puts the code on the clipboard. The address and the code are never logged. After a sign-in it shows the console picker. When the sign-in fails, it shows why (the code expired, the sign-in was declined, Microsoft could not be reached, or the sign-in failed) and a "Get a new code" button.
The console picker asks the streaming service for the consoles on the account and lists each by its name, with its power state as the service reports it. Before the first session, the setting "Session Auto Start" (`[session] start`, T134) decides: "Auto Start with Single Console", the default, starts a session on the account's one console at once; "Auto Start Last Connected Console" starts one on the console of the last session that showed a picture, when that console is listed, which the client remembers in `session.toml` in its state folder; "Off" never starts one without the user. Otherwise the user chooses a console with the mouse, or with Tab and Enter. When the list cannot be had or is empty, the picker says why and offers "Try again". The session runs in the same window, showing "Starting a session on <name>" until the console's first picture, with the controller or the keyboard and mouse that the configuration chooses. In the session, moving the mouse over the video shows a bar at the top with "End session"; it hides a few seconds after the mouse stops, and never shows while keyboard and mouse hold the pointer for the console. A click on "End session" is not sent to the console. The bar also has "Record": it opens a field with a name for the file, `seriousx-<date>-<time>.h264` in UTC in the Videos folder (`XDG_VIDEOS_DIR`, else `Videos` in the home folder, else the home folder); a name that is not a whole path is put in that folder. "Start" creates the file only if it does not exist, so a recording never overwrites a file, and says why when it cannot; on Unix only the user can read the file. The video is written from the next keyframe, which is asked of the console, in Annex B form as `seriousx record` writes it, with the last SPS and PPS of the stream first when the keyframe lacks them. While it records, a red badge at the top right counts the time, and "Record" reads "Stop recording"; the recording also ends with the session. Keys typed into the field are not sent to the console. The log never holds the file's path. The bar's "Settings" opens the [Settings window](#settings-window) over the video. When the session ends with the window open, the picker lists the consoles again and starts none, also when there is one; when the session failed, or the streaming service ended it, or the connection to the console was lost, one plain line above the list says why, and the log holds the detail.
At the top right of the console picker, on the heading's line, "Settings" and "Sign out" stay in one place whatever the picker shows (B22). "Sign out" asks "Sign out? The next sign-in needs a code." with "Sign out" and "Cancel"; confirmed, it drops every token the client holds, deletes the stored sign-in, and shows the sign-in screen with a new code. When the stored sign-in cannot be deleted, the sign-in screen says that it is still stored and that the next start signs in with it. It is not offered while a session starts or runs.
The window is titled "SeriousX" and carries the [logo](design/logo.md) as its icon. On Windows the icon is also embedded in `seriousx.exe`, so Explorer, the Start menu shortcut and the taskbar show it. On Linux the window has the application name `com.bizzeh.seriousx` (the Wayland application ID and the X11 window class), the Flatpak's ID, which the desktop uses to name it and to find its desktop file. The deb and rpm packages install the desktop file `com.bizzeh.seriousx.desktop` and the logo as the icon `com.bizzeh.seriousx`; the tar archive carries both. GNOME on Wayland takes the icon only from an installed desktop file; X11 also shows the window's own icon (B28).
While the window waits, it shows the loading screen: the [logo](design/logo.md), "SeriousX", "Loading" and a moving spinner. It shows when the window opens, while the stored sign-in is checked, and while a session starts until the console's first picture, with the console's name in small type beneath when the session was started from the picker. Beneath it, while a session starts, one line for each stage: the finished ones with how long they took ("Session ready after 12.3 s", "Connected after 1.1 s") and the current one with its running time ("Starting the session", "Connecting to the console", "Waiting for the first picture"). When a start fails before the first picture, the picker's reason line ends with the stage it had reached and how long it ran, for example "The session did not become ready in time. (Starting the session: 60.0 s)". `seriousx play` shows it from the moment its window can draw until the first picture.
Status: done (M7), accepted by the owner on Windows on 2026-12-11 (T84, T87): the start-up flow (T78), the sign-in screen (T79 and T124), the console picker (T80), the stream view (T81), the sign-out control (T82), the name in the window (T83), the loading screen (T121), the session progress (T118), recording in the stream view (T117), the window modes (T110) and the running title in the window title (T114).

### Controller input system
The client reads the controllers through its own controller input system, on each system's interfaces: Windows.Gaming.Input, with XInput for the guide button, on Windows, and the kernel's evdev devices, with hidraw for the trigger motors over Bluetooth, on Linux. A controller that is not laid out as an Xbox controller is read through SDL's controller database, read as data ([record](decisions/m9-controller-layer.md)). It replaced `gilrs`, which read the controllers until the owner decided on 2026-12-12 to remove it ([#193](https://github.com/bizzehdee/seriousx/issues/193)), with the setting that chose between the two. A configuration file that still has that setting's key, `system` in the `[input]` table, loads, and the key does nothing; the settings window removes it when it saves.

Rumble plays all four of the console's motors where the controller and the system allow. On Windows, Windows.Gaming.Input drives the trigger motors of Xbox controllers. On Linux, an Xbox One S, Series X|S or Elite Series 2 controller on Bluetooth is rumbled through its hidraw node, with its trigger motors, when the user can open the node: the deb and rpm packages install a udev rule, `70-seriousx-xbox-controllers.rules`, that opens the nodes of these controllers, and no other device, to the user at the seat. A controller connected before the package was installed must be connected again. Each report keeps the motors on for 2.55 seconds and is sent again every second while the rumble lasts, so the motors stop within 3 seconds when the client stops. Every other controller on Linux, and these without the rule, as in the Flatpak, which cannot install one (the owner's decision of 2026-12-12), rumble the two body motors through the kernel, with the trigger motors' rumble folded into the weak one, as the reference does for such gamepads.
Status: in progress (M10): the probes on both systems (T145), the database (T147), and the Windows and Linux backends (T148, T149) are done, each backend run by the owner with a controller on its system; the setting that chose the system (T146) went with `gilrs` ([#193](https://github.com/bizzehdee/seriousx/issues/193)). The trigger motors over Bluetooth on Linux (T150) are built, after a probe showed that the kernel's force feedback cannot reach them and the hidraw node can ([record](decisions/m9-controller-layer.md#linux-bluetooth-2026-12-12-t150)); the owner's check of them, the delay (T151) and the acceptance (T152) are to come.

### Scaling filter
The setting "Scaling Filter" (`[video] scaling_filter`, and `--scaling-filter` of `play`) chooses how the picture is scaled to the window, on the GPU in the renderer's draw, so that no copy and no queue is added: "Bilinear" (the default), "Catmull-Rom", "FSR 1", "FSR 1 (sharpened)" or "Lanczos-3". FSR 1 enlarges only, so a picture drawn smaller takes Catmull-Rom; "FSR 1 (sharpened)" adds FSR 1's RCAS in a second pass from a texture of the drawn size. Every renderer and both kinds of picture use it. It applies from the next session.
Status: done (M9, T139 and T140), as the owner asked. The [record](decisions/m9-scaling-filter.md) compares bilinear, Catmull-Rom, Lanczos and AMD's FSR 1, with their time per frame on the Windows target machine, the owner's choice and what stays unverified.

### Highest stream resolution
The setting "Resolution" (`[video] max_resolution`, and `--max-resolution` of `play` and `record`) asks the service for "Full", the console's own output size, or "Reduced", 720p. The service chooses by the system the client reports, Windows or Android, as both reference projects do ([record](decisions/m9-stream-resolution.md)); no size in between exists. It applies from the next start of the client.
Status: done (M9, T132 and T133); what "Reduced" gives the owner's console is unverified.

### Window modes
The window runs windowed, as a borderless window that fills the screen, or in exclusive full screen at the monitor's current resolution and refresh rate. The key of the next window mode, F11 by default, goes from one to the next on every screen of the window, in `seriousx` and `seriousx play`, and is not sent to the console; the settings window also sets the mode. On Wayland, where `winit` ignores exclusive full screen, the key switches between windowed and filling the screen, and a remembered exclusive mode fills the screen. The window opens in the last mode set, which the client keeps in `window.toml` in its state folder (`$XDG_STATE_HOME/seriousx`, else `~/.local/state/seriousx`; `%LOCALAPPDATA%\seriousx` on Windows); it never writes `seriousx.toml`.
Status: done (M7, T110): seen by the owner on Wayland; exclusive full screen is unverified on X11 and Windows. After each switch, by the key or by the settings window, a notice at the top centre names the mode now in use for 2 seconds, with the settings window's names (T135); the start in the remembered mode shows none.

### Settings window
"Settings" on the console picker opens a screen with the client's options: the input device (the first controller, keyboard and mouse, or a controller by name), the window mode, the decoder and the renderer ("Automatic" or a backend of this build), the present mode, the scaling filter, the audio catch-up, the network receive buffer, the highest resolution, the start of a session, and the recordings folder (empty for the Videos folder; "Select folder" opens the system's folder chooser, [desk check](decisions/m7-folder-chooser-desk-check.md)). "Save" stores them in `seriousx.toml` (`[input] input_device`, `[video] decoder`, `renderer`, `present_mode`, `scaling_filter` and `max_resolution`, `[audio] catch_up`, `[network] receive_buffer_kib`, `[session] start`, `[recording] folder`), edited in place so that the user's other keys and comments stay ([desk check](decisions/m7-settings-file-desk-check.md)); the window mode goes to the state file of the window modes. A file that cannot be read is never overwritten. The input device, the recordings folder, the scaling filter, the audio catch-up and the receive buffer apply from the next session, the window mode at once, and the decoder, the renderer and the present mode from the next start; `seriousx play`'s options override the file. Its "Keys" part sets the client's own keys ([spec](https://github.com/bizzehdee/seriousx/issues/112)): "Next window mode" (F11 by default), "Let go of the pointer" (Ctrl+Alt by default) and "Show or hide the delay overlay" (F3 by default, [spec](https://github.com/bizzehdee/seriousx/issues/119)). A binding is a key with any of Ctrl, Alt and Shift, or modifiers alone, set by clicking its button and pressing it; Escape cancels, and "Default" restores the default. It acts when its key is pressed with exactly its modifiers held, on every screen, but not while a text field has focus. Save refuses two actions on the same binding. The bindings apply at once and are stored in the `[keys]` table (`window_mode`, `let_go_pointer`, `show_overlay`, written as `Ctrl+Alt+Shift+Key` with the key's W3C `code` name, such as `F11` or `Ctrl+Shift+KeyP`); a binding at its default removes its key. "Controller buttons" opens an outline of an Xbox One controller, drawn with lines, for the controller chosen above it (the connected ones and those with a mapping): clicking a button, then pressing a button on the controller, makes that controller button send the clicked one; "Nothing" beside the outline makes it send nothing; "Default" restores the controller's mapping. Under a button the outline names the controller buttons that send it, and a button that none sends is faint. While the outline is shown, each controller button pressed lights up for a moment where it lands, with a line naming it. "Save" is on the outline's screen too. The mapping applies from the next session.

"Receive Buffer" sets the size of the network socket's receive buffer that the client asks for, in KiB, from 256 to 16384, 2048 (2 MiB) by default (#194): a larger buffer loses fewer packets while the client stalls. `receive_buffer_kib` in the `[network]` table of `seriousx.toml` holds it, `--receive-buffer <KIB>` of `play` replaces it for one run, and `record` reads it too. A value outside the limits is refused. The system may give less than asked: Linux caps it at `net.core.rmem_max`, which only the administrator can raise. With `--verbose` the log names the size asked for and the size given.
In a session started from the UI, "Settings" on the stream bar opens the same window over the video, and the stream goes on behind it ([spec](https://github.com/bizzehdee/seriousx/issues/163)). While it is open, clicks and key presses are its own and do not reach the console, though the client's own keys still act; the controller still plays, but while the outline waits for a controller button to be set the console gets the controller as released. "Save" applies the window mode, the keys, the recordings folder, the scaling filter and the audio catch-up at once; the input device, the controller buttons and the receive buffer from the next session; and the decoder, the renderer, the present mode, the resolution and the session start from the next start. In a session, each setting that waits is marked "Applies to the next session" or "Applies when SeriousX next starts" once its value differs from the one in use.
Status: done (M7): the options, their storage, the key bindings and the controller remapping (T111, T112, T119, T120). The window in a session: built (T163); the owner's check is pending.

### Title of the running game
The window title is "SeriousX - <title>", with the game or application that the console reports in its `/streaming/properties/titleinfo` messages. The client follows each such message: the title shows its title ID at once, then its name, which the client asks of Xbox Live's title service (TitleHub) with the web token, by title ID and then by package name ([decision](decisions/m7-title-name.md)). Each name is asked once in a session. When no name is found, the title ID stays; when the session ends, the title is "SeriousX" again. The log never holds the user's XUID, the title or its name.
Status: planned (M7).

### Command-line tool
Subcommands of the `seriousx` binary, for work before the UI exists. Without a subcommand the UI opens; `seriousx --help` prints the help. They sign in and print token expiry times (never the tokens), list consoles, report a ready session, and write received H.264 frames to a file.

`seriousx sign-in` exists. It signs in from the stored sign-in when there is one, and with a device code otherwise, and stores the sign-in in the credential store of the system. It prints the expiry time of the web token and of the streaming token. `--config <path>` names another configuration file. Without a configuration file, sign-in uses the built-in client ID.

`seriousx sign-out` exists. It deletes the stored sign-in. It needs no configuration file and no network.

`seriousx consoles` exists. It uses the stored sign-in and prints each console on the account with its name, server ID, type and power state. Without a stored sign-in it says to run `sign-in`. `--config <path>` works as for `sign-in`.

`seriousx session` exists. It uses the stored sign-in, starts a session on a console, sends the MSAL token when the session asks for it, reports how long the session took to be ready, and stops the session. `--console <name or server ID>` chooses the console and is not needed when the account has one. `--timeout <seconds>` sets the wait: 60 by default, 1 to 3600. A session that fails or is not ready in time is an error, and is stopped as well.

`seriousx record --output <file>` exists. It uses the stored sign-in, starts a session, connects to the console, completes the handshake and writes each received video frame to the file, which is then a raw H.264 stream that `ffplay` plays. It ends after `--seconds <n>` (10 by default, 1 to 3600), or when the connection or the session ends, and it always stops the session. It prints the number of frames and bytes, and the data rate when the video covers a second or more. `--console` and `--timeout` work as for `session`; the wait also applies to each answer of the console while connecting. The file must not exist: the subcommand does not overwrite a file. The file shows what the console screen showed, so treat it as private. Ctrl+C ends the program without stopping the session; the streaming service then ends the session when the keepalive requests stop.

`seriousx play` exists. It opens a window titled "SeriousX", sets up the GPU, selects a decoder and a renderer, signs in with the stored sign-in, starts a session on a console and shows its video until the window is closed, which ends and stops the session. `--console`, `--timeout` and `--config` work as for `record`. `--decoder <name>` and `--renderer <name>` name the only backend to try; an unknown name is refused with the list of names. `--present-mode <no-tearing|vsync|mailbox|immediate>` sets how pictures reach the display, `no-tearing` by default. With `--decoder=test-pattern` it shows the test pattern and needs no sign-in and no console.

`seriousx controllers` exists. It prints the name of each connected controller, one to a line, as `input_device` and `--input-device` take it, or says that none is connected. It needs no configuration file, no sign-in and no network. `play --input-device <name>` follows that controller and replaces `input_device` of the configuration file for one run; an empty name or one over 256 bytes is refused. `play` now reads its configuration file before the window opens, so an invalid file stops `play --decoder=test-pattern` too.

`seriousx record --capture <folder>`, which `--help` does not list because it is for recording test fixtures, also saves, as files in a new folder, the replies of the sign-in services that the run calls (see `sign-in --capture`), the raw replies of the streaming service before the connection (the console list, the session start, each session state and the delivery of the MSAL token), the console's two raw replies while connecting (its session description and its network addresses) and each message that the console sends on the `message` channel. One run saves up to 100 replies and up to 100 messages; a reply that comes again under the same name is saved as `<name>-2.json`, `<name>-3.json` and so on. They are the material for test fixtures and for learning what the console sends. The folder must not exist. The files hold the network addresses of the console and can name the account and what the console is running, so the folder is private: on Linux only the user can open it, and `/captures/` in the repository is ignored by Git.

`seriousx sign-in --capture <folder>`, also left out of `--help`, saves each reply of the sign-in services that the run calls, as a file in a new folder: the device code, each poll for the sign-in, the refresh, the Xbox user token, the two XSTS tokens and the streaming token. No token reaches the files: every string in a reply is replaced with a placeholder of the same shape, except in the fields that hold no secret, such as the address the user opens, the error code and the expiry times. A sign-in with a code is captured only when no sign-in is stored, so run `seriousx sign-out` first. The folder must not exist, and is private as for `record`.

`seriousx play --measure`, which `--help` does not list because it is for measuring the client, gathers each session's performance figures (T153): the median, the 95th and 99th percentiles and the maximum of each stage's delay; the GPU time of each frame's drawing, where the device has timestamp queries; each step of presenting a picture, and when the GPU finished each frame, after its present and after its last packet, to within about 0.3 ms (T155); each thread's share of one core, sampled every 5 seconds from the first picture; the most resident memory seen, and the most GPU memory that the renderer's device holds where the backend reports it (T155); the stretches in which the socket is not read, their share of the time, the time to handle each packet and the socket's receive buffer size (T154); the time to decode each sound packet, the waits of the sound's pushes and of its output for the playout's lock, the output's work in each call, the device's buffer and latency, the low end and median of the sound waiting to play while it plays, and the underruns, drops and catch-ups (T156); and, in the first session, the time from the client's start to its first picture. With `--verbose` the log gets the processor use, the memory and the GPU time every 5 seconds. When the session ends, the figures are written to standard output and to the log. The method and the baseline are in [the baseline record](decisions/m11-baseline.md).

When the account has more than one console and `--console` is absent, `session`, `record` and `play` list the consoles with numbers and their power state and ask which one to use, if standard input is a terminal; otherwise they end with the message that names `--console`.

Every subcommand takes `--verbose`. It writes the progress messages of the client to standard error. Without it, only warnings of the client are written. Messages of the libraries are never written, because they can hold network addresses and session descriptions.

On a Linux system with no credential store, the subcommands use a file that only the user can open, and `sign-in` says so.
Status: planned (M1 to M3).

### Packages
On Windows: an MSI installer and a zip archive. On Linux: a Flatpak package, a deb package, an rpm package and a `tar.gz` archive. The deb and the rpm install the udev rule `70-seriousx-xbox-controllers.rules` in `/usr/lib/udev/rules.d/`, for the trigger motors of Xbox controllers on Bluetooth (see [Controller input system](#controller-input-system)); the `tar.gz` carries it for a user to install.
A tag `release/X.Y.Z` starts a release workflow that builds every package at version X.Y.Z and attaches all but the Flatpak to the GitHub release of the tag, replacing the packages of an earlier run. The Flatpak, with the application ID `com.bizzeh.seriousx`, is published on Flathub, which builds it from source; Flathub's update checker follows the release tags.
Status: planned (M8); the tools are chosen ([record](decisions/m8-packaging-tools.md), T88). Built: the Windows zip (`packaging/windows/zip.ps1`, T89), the MSI (`packaging/windows/msi.ps1`, T90), the Linux `tar.gz` (`packaging/linux/tar.sh`, T91), the deb (`packaging/linux/deb.sh`, T92) and the rpm (`packaging/linux/rpm.sh`, T93). The release workflow: `.github/workflows/release.yml` (T136), not yet run.

## Open questions

None.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-13 | Changed | User interface and Settings window: "Settings" on the stream bar opens the window in a session, which says when each setting applies ([T163](https://github.com/bizzehdee/seriousx/issues/163)). |
| 2026-12-12 | Changed | Audio stream: on Linux the output asks for 256-frame periods, halving the device's latency ([T156](https://github.com/bizzehdee/seriousx/issues/156)). |
| 2026-12-12 | Changed | Command-line tool: `play --measure` also gives the sound path's figures ([T156](https://github.com/bizzehdee/seriousx/issues/156)). |
| 2026-12-12 | Added | Settings window and command-line tool: the network receive buffer, `[network] receive_buffer_kib` and `--receive-buffer` ([#194](https://github.com/bizzehdee/seriousx/issues/194)). |
| 2026-12-12 | Changed | Command-line tool: `play --measure` also gives the present's steps, when the GPU finished each frame, and the GPU memory (T155). |
| 2026-12-12 | Changed | Command-line tool: `play --measure` also gives the socket's figures (T154). |
| 2026-12-12 | Added | Command-line tool: `play --measure`, the performance figures of a session (T153). |
| 2026-12-12 | Removed | Controller input system, Gamepad input and Settings window: `gilrs`, the "Input System" setting and `--input-system`; the client's own system is the only one, and an old `system` key is ignored ([#193](https://github.com/bizzehdee/seriousx/issues/193)). |
| 2026-12-12 | Changed | Controller input system and Packages: the trigger motors of Xbox controllers on Bluetooth through hidraw, the udev rule in the deb, rpm and tar, and the trigger rumble folded into the weak motor elsewhere on Linux (T150). |
| 2026-12-12 | Changed | Controller input system: in the Flatpak, the body motors only, as the owner decided (T150). |
| 2026-12-12 | Changed | Controller input system: the Bluetooth probe of T150 is done; the trigger motors answer through hidraw. |
| 2026-12-12 | Changed | Command-line tool: `record --capture` also saves the console list, the session start, each session state and the MSAL delivery (#29). |
| 2026-12-12 | Changed | Command-line tool: `sign-in --capture`, and `record --capture` also saves the replies of the sign-in services, with every token replaced (#13). |
| 2026-12-11 | Changed | Controller input system: the probes (T145) and the Linux backend (T149) are done, and T150 waits for a Bluetooth controller. Gamepad input and rumble: rumble is scaled for Xbox One-family pads on `xpad` (#192). |
| 2026-12-11 | Changed | Links to tasks, bugs, specs and summaries point at their GitHub issues and milestones, where they moved. |
| 2026-12-11 | Changed | User interface: the window and the program carry the logo as their icon, and the Linux application name is `com.bizzeh.seriousx`, with a desktop file in the packages (B28). |
| 2026-12-11 | Changed | Controller input system and Settings window: the "Input System" setting and the native backends, built (T146 to T149). |
| 2026-12-11 | Added | Controller input system, planned (M10), as the owner asked. |
| 2026-12-11 | Changed | Command-line tool: `record --capture` is left out of the help, as the owner asked. |
| 2026-12-11 | Changed | Stream recovery: the forced decoder error for the recovery test (T97), and the error messages done (T99). |
| 2026-12-11 | Changed | User interface: the reason in a message box when the client cannot run, and clearer reasons for a console that cannot be reached and a sign-in that cannot be checked (T99). |
| 2026-12-11 | Changed | Audio stream and Settings window: Audio Catch Up (T144). |
| 2026-12-11 | Changed | Latency overlay: the bitrate and the resolution, the figures in the log with `--verbose`, and a hidden start (T141 to T143). |
| 2026-12-11 | Changed | User interface: "Settings" and "Sign out" at the top right of the console picker (B22). |
| 2026-12-11 | Changed | Scaling filter and Settings window: the option, done (T140). |
| 2026-12-11 | Changed | Scaling filter: the four filters the owner chose (T139). |
| 2026-12-11 | Changed | Scaling filter: the record of the filters (T139). |
| 2026-12-11 | Changed | Latency overlay: the data rate and the picture size, planned (T141). |
| 2026-12-11 | Changed | Backend selection: a 32-bit FFmpeg is refused with what to install (B20). |
| 2026-12-11 | Changed | Backend selection: a link to the FFmpeg decoder's record (T128). |
| 2026-12-11 | Changed | Backend selection: the `ffmpeg` decoder (T129). |
| 2026-12-11 | Changed | Backend selection: the FFmpeg decoder is loaded at run time and offered only when installed. |
| 2026-12-11 | Added | Scaling filter, planned, as the owner asked. |
| 2026-12-11 | Changed | Settings window, window modes and the notice: the owner's names for the options ("Resolution", "Session Auto Start", "Windowed full screen"). |
| 2026-12-11 | Changed | Backend selection: the `software` renderer (T131). |
| 2026-12-11 | Changed | Highest stream resolution: Full or Reduced, in the settings window, the file and the command line (T133). |
| 2026-12-11 | Changed | Window modes: the notice naming the mode after each switch (T135). |
| 2026-12-11 | Changed | User interface and Settings window: the setting for starting a session by itself (T134). |
| 2026-12-11 | Changed | Latency overlay: the figures measured on Windows (T95). |
| 2026-12-11 | Changed | Packages: the release workflow (T136). |
| 2026-12-11 | Changed | Packages: the MSI (T90). |
| 2026-12-11 | Changed | Packages: the rpm (T93). |
| 2026-12-11 | Changed | Packages: the deb (T92). |
| 2026-12-11 | Changed | Packages: the Linux `tar.gz` (T91). |
| 2026-12-11 | Changed | Packages: the Windows zip (T89). |
| 2026-12-11 | Changed | Packages: the release workflow on `release/X.Y.Z` tags, and the Flatpak on Flathub (T136 to T138), as the owner asked. |
| 2026-12-11 | Changed | Packages: the tool for each format is chosen (T88). |
| 2026-12-11 | Changed | User interface: done, from the owner's acceptance run (T84). |
| 2026-12-11 | Changed | Window modes: a notice naming the mode after each switch is planned (T135), as the owner asked. |
| 2026-12-11 | Changed | User interface: a setting for starting a session by itself is planned (T134), as the owner asked. |
| 2026-12-11 | Changed | Stream recovery: reconnect backs off 5, 15 and 30 seconds, and its count starts again only after 60 seconds connected (B14). |
| 2026-12-11 | Added | Backend selection: a software decoder and renderer to force; Highest stream resolution, planned, as the owner asked. |
| 2026-12-11 | Changed | Stream recovery: the console's own disconnect ends the session, and reconnect has 3 tries in all (B12). |
| 2026-12-11 | Changed | Stream recovery: reconnect after a lost connection, up to 3 tries (T96). |
| 2026-12-10 | Changed | Gamepad input and settings window: controller button remapping per controller, on an outline of the controller (T120). |
| 2026-12-10 | Changed | Latency overlay and settings window: the overlay's key is a key binding, F3 by default (T119). |
| 2026-12-10 | Changed | Settings window, window modes and keyboard and mouse input: the client's keys can be changed, in the `[keys]` table; the window modes' stale status corrected (T112). |
| 2026-12-10 | Changed | Settings window: the options, stored in `seriousx.toml`; backend selection: the file's keys, and the stale status corrected (T111). |
| 2026-12-10 | Changed | User interface: the running title's name in the window title, from TitleHub (T114). |
| 2026-12-10 | Changed | User interface: three window modes switched with F11 and remembered, with exclusive full screen as the owner chose (T110). |
| 2026-12-10 | Changed | User interface: recording in the stream view (T117). |
| 2026-12-10 | Changed | User interface: the stages of a session start with their times, and the failing stage on the picker (T118). |
| 2026-12-10 | Changed | User interface: the picker also says when the streaming service ended a session or the connection was lost (B9). |
| 2026-12-10 | Changed | User interface: the loading screen with the logo, in the UI and in `seriousx play` (T121). |
| 2026-12-10 | Changed | User interface: the application name "SeriousX" on Linux, beside the title (T83). |
| 2026-12-10 | Changed | User interface: the sign-out control on the console picker, which asks first (T82). |
| 2026-12-10 | Changed | User interface: the stream view's "End session" bar, and the reason a session ended on the picker (T81). |
| 2026-12-10 | Changed | User interface: the console picker, and a session started from it in the same window (T80). |
| 2026-12-10 | Changed | Gamepad input: X and Y arrive swapped on an `xpad` pad with no SDL mapping (B8), left for T120. |
| 2026-12-10 | Changed | Gamepad input: the triggers of a Linux pad that `gilrs` has no SDL mapping for are read from its axes (B7). |
| 2026-12-10 | Changed | User interface: the sign-in address opens in the browser, and a button copies the code (T124). |
| 2026-12-10 | Changed | User interface: the sign-in screen, with the code, the minutes left and the reason of a failure (T79). |
| 2026-12-10 | Changed | User interface and Command-line tool: `seriousx` alone opens the UI, which shows the first screen from the stored sign-in (T78). |
| 2026-12-10 | Changed | Keyboard and mouse input: the mouse works in Edge on the console; the dashboard takes no mouse (B6). |
| 2026-12-10 | Changed | Keyboard and mouse input: built by T108; the keyboard works on the dashboard, the mouse has no effect there. |
| 2026-12-10 | Changed | Keyboard and mouse input: how it is chosen, which keys are sent, how the pointer is held and let go, and no wheel, as the owner decided for T108. |
| 2026-12-10 | Changed | Keyboard and mouse input: sent as keyboard and mouse frames, as the owner decided from T107. |
| 2026-12-10 | Changed | Command-line tool: `controllers` and `play --input-device` exist (T109). |
| 2026-12-10 | Changed | Gamepad input and rumble: B3 is fixed, so the controller works on Linux with such a keyboard plugged in. |
| 2026-12-10 | Changed | Gamepad input and rumble: which device is followed, and the input device setting; Command-line tool: `controllers` and `--input-device`, planned. As the owner decided for T109. |
| 2026-12-10 | Changed | Audio stream and Gamepad input and rumble: the owner's checks on Linux. |
| 2026-12-10 | Changed | Keyboard and mouse input: the device followed when no input device is set. |
| 2026-12-10 | Changed | Video stream and Latency overlay: done on Linux too. |
| 2026-12-10 | Changed | Gamepad input and rumble: working on Windows. |
| 2026-12-10 | Changed | Audio stream: done on Windows, from the owner's 10-minute run. |
| 2026-12-10 | Changed | User interface: a loading screen until the first picture, as the owner asked. |
| 2026-12-10 | Changed | Settings window: controller button remapping, as the owner asked. |
| 2026-12-10 | Changed | Audio stream: held 40 ms behind the picture, with drift corrected. |
| 2026-12-10 | Changed | Audio stream: decode and output exist. |
| 2026-12-10 | Changed | Command-line tool: the choice among several consoles in the terminal. |
| 2026-12-10 | Changed | Latency overlay: done on Windows, from the owner's run. |
| 2026-12-10 | Changed | Latency overlay: built, with a font of the system and F3. |
| 2026-12-10 | Changed | Stream recovery: the keyframe request on demand and decoder recovery exist. |
| 2026-12-10 | Changed | Video stream: live video shows in the window, from the owner's run on Windows. |
| 2026-12-10 | Changed | `seriousx play` shows the console's video, with `--console`, `--timeout` and `--config`. |
| 2026-12-10 | Changed | User interface: recording, session progress and the settings window, and a UI equivalent for every user action of the command line, as the owner asked. |
| 2026-12-10 | Changed | Console list and session start: the user chooses among several consoles, as the owner asked. |
| 2026-12-10 | Changed | Backend selection: the renderer shows pictures in GPU memory. |
| 2026-12-10 | Changed | Backend selection: the `gpu-video` decoder exists. |
| 2026-12-10 | Added | The `play` subcommand with `--decoder`, `--renderer` and `--present-mode`. The test-pattern decoder is done; backend selection is in progress. |
| 2026-12-10 | Added | Keyboard and mouse input with a choice of the input device, window modes, the settings window, and the title of the running game in the window title, as the owner asked. |
| 2026-12-10 | Changed | `--capture` also saves the console's messages on the message channel. |
| 2026-12-10 | Added | The `--capture` option of the `record` subcommand. |
| 2026-12-10 | Added | The `record` subcommand and the `--verbose` option of the command-line tool. |
| 2026-12-10 | Added | The `session` subcommand of the command-line tool. |
| 2026-12-10 | Added | The `consoles` subcommand of the command-line tool. |
| 2026-12-10 | Changed | `sign-in` needs no configuration file: the client ID has a built-in default. |
| 2026-12-10 | Changed | The subcommands use a file for the sign-in on a Linux system with no credential store. |
| 2026-12-10 | Added | The `sign-out` subcommand of the command-line tool. |
| 2026-12-10 | Changed | The `sign-in` subcommand stores the sign-in and uses a stored one. It prints two expiry times, not five. |
| 2026-12-10 | Added | The `sign-in` subcommand of the command-line tool. |
| 2026-12-10 | Changed | The command-line tool is a set of subcommands of the `seriousx` binary, and "Windows package" became "Packages" with six formats for Windows and Linux, both as the owner decided. |
| 2026-12-10 | Created | Twelve features taken from the scope, design and milestones of the owner's handover. |
