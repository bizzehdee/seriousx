# An Android version

Task [#220](https://github.com/bizzehdee/seriousx/issues/220): research of 2026-12-27, from the sources of the crates that the lock file names, this repository, and the pages in [Sources](#sources). What it says comes from reading, except for [what the emulator showed](#what-the-emulator-showed) later.

## Recommendation

Go on with one codebase, in this order: a try that compiles and shows a picture on one phone, then an APK to install by hand, then Google Play. It requires a controller. The sign-in, console list, session, network and sound code can stay as it is. The video decoder, controllers, token store, app lifecycle and packaging are new work.

Google Play is the uncertain part, not the code. See [Google's rules](#googles-rules).

## What the code needs

| Part | On Android | Work |
|---|---|---|
| `core`, `signalling`, `transport`, `input`, `renderer-wgpu` | No code for one system in them. | None expected |
| `audio` | `cpal` 0.18.2 has an AAudio backend. It asks for the low-latency mode only with its `realtime` feature. | Turn the feature on, and measure |
| `auth` | Would ask for the Linux Secret Service, which Android does not have. | Another store, below |
| TLS (`rustls-platform-verifier`) | Uses Android's own certificate check, through a small Kotlin part that Gradle adds, and needs a call at the start. | Small |
| `decoder-gpu-video` | Its build rules accept Android. Which phones have Vulkan Video for H.264 was not found. | A try only |
| `decoder-ffmpeg` | Loads an FFmpeg that the user installed. Android has none to load. | Leave out |
| `controllers-native`, `keep-awake`, `desktop-notifications`, `file-actions`, `process-figures` | Each has a branch for "another system" that does nothing. | Android branches for the first two; the rest can wait |
| `game-shortcuts`, `terminal-attach` | Mean nothing there. | Leave out |
| `arboard` (clipboard) | Has no Android part, so it should not compile. | Leave out, or use Android's own |
| `rfd` (folder chooser) | Made for desktop systems. | Leave out |
| `app` | The window comes from `winit`, which supports Android. The folders come from XDG variables, which are not set there. The program is an executable, where Android loads a library. | An entry crate, folders, and a layout for small screens |

`app` forbids unsafe code, and Android's entry point needs an unsafe attribute. So the entry goes in a new small crate, and the decoder and the controllers in two more, as the design of [Future backends](../future-backends.md) already asks.

## Video

MediaCodec through the NDK, asked for low latency (`low-latency`, from Android 11). The documents promise no figure, and a phone may not support it. How the picture reaches the screen has three forms:

| | How | For | Against |
|---|---|---|---|
| A | Read the decoded picture into memory, and give it as `FrameData::Cpu` | Fits `VideoDecoder` and every renderer unchanged | Copies about 3 MB for each frame at 1080p |
| B | Take it as a hardware buffer, and import it in Vulkan | No copy | `wgpu` 30 has no import for these buffers, and its Vulkan part has no external textures. It needs Vulkan code of our own, for formats that differ between phones. |
| C | Let the decoder draw on its own surface, beneath the window's | The shortest way | The video leaves the renderer: no scaling filter or screenshot from it, and the notices need a transparent window |

Start with A, measure it on a phone, and build B or C only if the copy shows. This is the rule that [Future backends](../future-backends.md#zero-copy-for-fallback-decoders) already has.

## Controllers

- `winit` 0.30.13 passes a controller's buttons on as keys without a name. It handles a stick's movement as if it were a finger on the screen, so it cannot be used for sticks and triggers.
- So a small Android activity takes the controller's events first and hands them to a new controller crate. This needs `GameActivity`, and a little Java or Kotlin.
- Rumble goes through the controller's own `VibratorManager`, from Android 12. Whether the trigger motors can be reached, and whether the Xbox button reaches an app at all, was not found: a phone has to show it.

## Tokens

`android-native-keyring-store` 2.0.0 (MIT or Apache-2.0) fits the `keyring-core` 1 that the client uses. It encrypts with a key in the Android Keystore, and keeps the result in the app's own storage. This meets [the rule for stored tokens](../data.md), with one addition: the app must be left out of Android's backups. The crate needs a desk check before use. There must be no fallback to a plain file.

## Lifecycle

- Android takes the window's surface away when the app leaves the screen. The client has no handling for that today: it builds its window once.
- Staying connected in the background needs a foreground service, a notice that stays, and for Google Play a declaration with a video of it.
- Decided by the owner on 2026-12-27: the session ends when the app leaves the screen, and the app says so on return.
- Keeping the screen on is one flag of the window.

## Building and packaging

- Gradle, with `cargo-ndk` for the Rust library. The APK and the bundle come from the same project and the same library.
- `arm64-v8a` for phones. `x86_64` too, only for the emulator.
- Android 12 (API 31) or later, for rumble and the low-latency decoder. Target API 36, which Google Play asks of new apps since 2026-08-31.
- NDK r28 or later, which gives the 16 KB pages that Google Play asks for.
- **Signing.** Google makes the app signing key and keeps it, as the owner decided on 2026-12-27; what is installed from Google Play is signed with it. An APK signed by anyone else can therefore not update that app, nor the other way round, and none is offered. The owner makes the upload key, which only shows Google that a bundle is theirs, and which Google can replace. It is in GitHub too, in an environment that the owner must approve for each run, and in a job that builds nothing ([#279](https://github.com/bizzehdee/seriousx/issues/279), [how a release goes](../working-rules.md#the-android-bundle)).

## Google's rules

### An APK outside Google Play

- Google now asks that every app on a certified phone comes from a registered developer. It began on 2026-09-30 in Brazil, Indonesia, Singapore and Thailand for the named stores, and is to cover every country and sideloaded apps "in 2027". Google's page gives no day.
- A full account costs $25 once and asks for a government ID. A free one, without ID, reaches 50 devices, each added by its owner.
- Without registration a user can still install the APK, after a one-time setup that takes 24 hours. Installing with `adb` is not checked.

An existing Google Play developer account serves instead: its verified identity counts, and Play Console registers apps handed out elsewhere too, by an APK signed with their key. For an APK that anyone can install, the owner needs that or the full account.

### Google Play

| Rule | For this client |
|---|---|
| A personal account made after 2023-11-13 needs a closed test with 12 testers for 14 days on end | Asked only of accounts made after that day. With a newer one, the owner has to find 12 people |
| Reviewers must be given what they need to sign in and use the app | **The largest risk.** They need a Microsoft account with a console that is on, or one that can play from the cloud |
| No name, logo or text that suggests a link with the owner of a trademark | The name and the logo do not use Microsoft's. The description has to name the console, plainly and with "not made by Microsoft". The rules do not say that such a line is enough |
| Data safety form and a privacy policy, even for an app that collects nothing | A page to write. How the sign-in and the stream are to be declared needs a careful reading of the form |
| Account deletion | Asked of apps in which an account can be made. This one makes none |
| AI-generated content | About apps that make content for their users. No rule was found on how an app's code was written |

Other clients of this kind have been on Google Play, by third-party lists. Whether they are there today could not be confirmed.

## Touch controls

None. The owner decided on 2026-12-27 that the Android version requires a controller: a controller's buttons on a touch screen would not play well. The menus still work by touch. The app has to say so when no controller is connected, and the description on Google Play too.

## Testing

The emulator can show the menus and the sign-in. The delay, the decoder, Bluetooth controllers, rumble and the lifecycle need a real phone with Android 12 or later, on the console's network.

## What the emulator showed

Tried on 2026-12-27 ([#267](https://github.com/bizzehdee/seriousx/issues/267)), in an Android 16 emulator on a computer's GPU. **No phone was used**, so none of the times say what a phone does.

- The whole client compiles and runs as one library, from the same source.
- MediaCodec decoded a synthetic 1080p stream at 60 frames per second without losing one: 5.6 ms from frame to picture in the middle, 6.6 ms at the 95th percentile. The copy into memory is in these times.
- Decoders order the colours differently: the emulator's gives three planes, where most phones are said to give two. The decoder's `image-data` tells.
- The Android 12 emulator cannot run it: its driver reports a largest buffer of 0 bytes. That Android has to be tried on a phone.
- Sticks come in batches with the screen's frames, unless the view asks for them unbuffered.
- `allowBackup="false"` does not keep an app's data from a move to a new phone. The rules for data extraction do.

### The token store

Desk check of `android-native-keyring-store` 2.0.0: MIT or Apache-2.0, 1,906 lines, no known advisory. It makes an AES key in the Keystore, encrypts with GCM and a new nonce from the system each time, and keeps the result in the app's private preferences. It logs no secret. It brings `jni` 0.21 beside the 0.22 that `winit` uses. In the emulator the client's store saved, read and deleted a value.

### What a phone showed

Tried later on 2026-12-27, on one recent phone with Android 17, with the decoder's test and a synthetic 1080p stream.

- The phone's own decoder needs 13 to 16 ms for a picture in the middle, and up to 21 ms at the 95th percentile. That is two to three times the emulator's figure.
- The copy into memory takes about 1.5 ms of this, so the forms B and C would save little there.
- Waiting 14 ms for each picture lost 20 of 300. The decoder now waits until a frame is 33 ms old, which lost 2. Frames behind a slow decoder wait less, so no queue grows.
- `low-latency` made it about 1.5 ms slower on this phone, which does not claim to support it. It stays on until a real stream was measured.
- In a session, a console's stream of 1440p came to 38 to 42 frames per second: about 36 ms to decode a frame, 46 ms from its arrival to the screen, and no packet lost. So the owner chose 720p as the phone's default.
- At 720p over Wi-Fi, five minutes came to 57 to 61 frames per second, about 24 ms from a frame's arrival to the screen, with no packet lost. The owner finds it stable. The sound had 39 short gaps, many of them when the round trip rose from about 7 ms to 20 to 35 ms.
- Later that day the times came down ([#272](https://github.com/bizzehdee/seriousx/issues/272)). The decoder is given frames while it works on others, the memory of a shown picture serves the next one, and decoders of Google's chips are asked for no low latency. For the synthetic streams the time in the middle is now 10 to 11 ms at 720p, 12.5 ms at 1080p and 15 ms at 1440p, with 286 to 294 of 300 pictures shown. In sessions 720p then took 11 ms to decode and 17 ms in all, and 1440p 16 ms and 23 ms, at 58 to 60 frames per second.
- The client's count of frames is not what the eye gets. At 1440p it said 59 per second, while Android reported 55 new pictures per second on the screen: one refresh in 13 repeated a picture. Android holds an app of the category "game" to 60 refreshes per second unless it asks for more, and two pictures within one refresh cost one of them. During a session the app now asks for the fast rate of a screen that has one ([#275](https://github.com/bizzehdee/seriousx/issues/275)). With it, 60 new pictures per second reached the screen, and a picture stayed for 33 ms or longer 28 times in 988, where it was 65 in 868. The times between pictures vary more, mostly from 8 to 25 ms, as each is shown when it is ready.
- The phone's decoder offers no setting for its batches, and took no notice of a higher rate.

On an older phone with Android 12, on the same day:

- The app closed as it opened, as the driver allows no view of the surface in another format ([#270](https://github.com/bizzehdee/seriousx/issues/270)). With that fixed it opens and gives a sign-in code.
- Its decoder took 7.4 ms for a synthetic picture of 720p in the middle, and 11.7 ms for one of 1080p, with 299 of 300 pictures in both. It is faster than the newer phone's.
- The phone is set to ignore the direction that an app asks for. Held upright, it shows the app as a strip across the middle; turned on its side, the app fills the screen.
- With the changes of [#272](https://github.com/bizzehdee/seriousx/issues/272) a session of 720p took 3.6 ms to decode and 5.3 ms in all, and one of 1440p 7 ms and 9 ms, both at 60 frames per second. Its screen refreshes 60 times per second: 58.6 and 56.9 new pictures per second reached it.
- Both phones can show 1440p at 60 frames per second. 720p stays the default on phones to save the battery, as the owner decided, and "Full" is a choice.

### Not done

- `cpal` asks for Android's low-latency sound only with its feature `realtime`, which adds the crate `audio_thread_priority` (MPL-2.0). It is off until the sound of a phone is measured.

## Proposed work

1. A try: compile every shared crate, start the window on a phone, decode with form A, and measure it. It ends with "go on" or "stop".
2. The entry crate, folders, TLS and the token store: sign in and list the consoles.
3. The MediaCodec decoder and the sound.
4. Controllers and rumble.
5. The lifecycle, and a layout for small screens.
6. The signed APK, and its registration in Play Console.
7. Google Play: the privacy policy, the forms, the way in for reviewers, and the bundle.

## Open questions

For the owner:

1. Whether to go on, with the try first.
2. Which phone or tablet there is to test on, and its Android version.
3. Whether Google Play is wanted from the start, or the APK alone.

## Sources

Read on 2026-12-27. The pages are not archived: they are Google's and GitHub's living documents.

- [Developer verification](https://developer.android.com/developer-verification/guides), its [page for Play Console](https://developer.android.com/developer-verification/guides/google-play-console), its [FAQ](https://developer.android.com/developer-verification/guides/faq) and [limited distribution](https://developer.android.com/developer-verification/guides/limited-distribution)
- Google Play: [target API level](https://support.google.com/googleplay/android-developer/answer/11926878), [testing](https://support.google.com/googleplay/android-developer/answer/14151465), [app signing](https://support.google.com/googleplay/android-developer/answer/9842756), [intellectual property](https://support.google.com/googleplay/android-developer/answer/9888072), [impersonation](https://support.google.com/googleplay/android-developer/answer/9888374), [data safety](https://support.google.com/googleplay/android-developer/answer/10787469), [AI-generated content](https://support.google.com/googleplay/android-developer/answer/14094294), [account deletion](https://support.google.com/googleplay/android-developer/answer/13327111), [foreground services](https://support.google.com/googleplay/android-developer/answer/13392821), [review access](https://support.google.com/googleplay/android-developer/answer/9859455)
- Android: [low-latency decoding](https://source.android.com/docs/core/media/low-latency-media), [page sizes](https://developer.android.com/guide/practices/page-sizes), [controller input](https://developer.android.com/games/sdk/game-controller/controller-input), [`InputDevice`](https://developer.android.com/reference/android/view/InputDevice), [`MediaFormat`](https://developer.android.com/reference/android/media/MediaFormat)
- [`android-native-keyring-store`](https://docs.rs/crate/android-native-keyring-store/latest), [`android-activity`](https://docs.rs/android-activity/latest/android_activity/), [`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk)
- [GitHub environments](https://docs.github.com/en/actions/managing-workflow-runs-and-deployments/managing-deployments/managing-environments-for-deployment)
- Crate sources in the lock file: `cpal` 0.18.2, `winit` 0.30.13, `android-activity` 0.6.1, `wgpu-hal` 30.0.2, `gpu-video` 0.5.0, `arboard` 3.7.0, `rfd` 0.18.0, `rustls-platform-verifier` 0.7.1
