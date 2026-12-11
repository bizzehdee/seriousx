# Microsoft Learn: excerpts for T122

Retrieved 2026-12-11 through the Microsoft Learn documentation service. Short excerpts only; each with its address.

## Windows.Gaming.Input: gamepad and vibration

<https://learn.microsoft.com/windows/uwp/gaming/gamepad-and-vibration>

- Buttons: "the four directions of the D-pad, left and right bumpers, left and right thumbstick press, A, B, X, Y, View, and Menu" (the `GamepadButtons` bitfield; no guide button).
- Vibration: `GamepadVibration` has `LeftMotor`, `RightMotor`, `LeftTrigger` and `RightTrigger`, each 0.0 to 1.0. "Xbox One gamepads are equipped with a total of four independent vibration motors"; "Xbox 360 gamepads are not equipped with impulse triggers".
- `Windows.Gaming.Input.Gamepad` "also supports Xbox 360 gamepads".

## XInput

<https://learn.microsoft.com/windows/win32/xinput/getting-started-with-xinput>

- Vibration: "The controller contains two rumble motors that can be independently controlled by passing values to the XInputSetState function" (`XINPUT_VIBRATION`: `wLeftMotorSpeed`, `wRightMotorSpeed`; no trigger motors).

## GameInput

<https://learn.microsoft.com/gaming/gdk/docs/reference/input/gameinput/interfaces/igameinputreading/methods/igameinputreading_getsystembuttonstate?view=gdk-2610>

- `IGameInputReading::GetSystemButtonState`: "Retrieves the state of the system buttons, such as the Guide and Share buttons, from an input reading." In GameInput v4 system buttons are the input kind `GameInputKindSystemButton`. "System button input is delivered only while the application has focus, unless background input is enabled".
- It replaces `RegisterSystemButtonCallback` (to v3), which replaced `GameInputGuideButtonCallback` (v0).

<https://learn.microsoft.com/gaming/gdk/docs/reference/input/gameinput/gameinput_members?view=gdk-2604>

- Functions include `GameInputReadingCallback`, "a callback for new reading arrival events".

<https://learn.microsoft.com/gaming/gdk/docs/features/common/input/overviews/input-faq?view=gdk-2610>

- Platforms: "Windows 10 (version 19H1/May 2019 update and later)" and Windows 11.
- "GameInput also provides extra functionality not available in XInput, like access to the impulse trigger found in XBOX One controllers".
- "GameInput uses C++ interfaces instead of flat C functions."
- An application that cannot find GameInput: "For versions v.1 and later, this requires a Microsoft.GameInput package, which the user can install from the MSI package".

<https://learn.microsoft.com/gaming/gdk/docs/features/common/input/overviews/input-nuget?view=gdk-2610>

- "Although modern versions of Windows support GameInput out of the box, PC games must incorporate the GameInput redistributable into their respective installers."
- "Starting with GameInput 4.0, the NuGet package also includes `GameInputRedist.dll`, a version of the GameInput runtime that you can deploy next to your game's executable".

<https://learn.microsoft.com/gaming/gdk/docs/features/common/input/overviews/input-versioning?view=gdk-2610>

- "The original v.0 API from the original `GameInput.h` header is still supported, but that API remains static."

## The guide button and the Game Bar

<https://learn.microsoft.com/gaming/gdk/docs/gdk-dev/pc-dev/handheld/handheld-launchers?view=gdk-2610>

- In the Full Screen Experience "Windows has exclusive access to the Guide button on controllers". "To ensure compatibility with existing experiences that use the Guide button, a player can press View+Menu to send a Guide button to the focused application."

<https://learn.microsoft.com/windows/apps/develop/settings/settings-windows-11>

- `HKCU\Software\Microsoft\GameBar` value `UseNexusForGameBarEnabled`: the toggle "Gaming -> Game Bar -> Allow your controller to open Game Bar".
