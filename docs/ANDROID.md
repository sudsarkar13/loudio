# Loudio on Android (experimental)

## Build

Needs the Android SDK and NDK, JDK 17 and CMake. 64-bit ARM only.

```bash
scripts/build-android.sh
```

The APK is written to
`src-tauri/gen/android/app/build/outputs/apk/universal/debug/`. It is a debug
build; there is no signed release build yet.

`src-tauri/gen/` is generated and not kept. The script recreates it and copies in
`src-tauri/android/`.

## How it differs from the desktop

- whisper.cpp is linked into the app; the default model is `base` (about 148 MB),
  downloaded on first use.
- Microphone only. Choosing audio files is not supported yet.
- Translation into languages other than English is not supported.
- No in-app updates yet.

## Floating dictation

An accessibility service shows a microphone button while a text field has focus.
Hold it, speak, release: the text is typed into that field.

To try it:

1. Install the APK, open Loudio, allow the microphone and record once so the
   model downloads.
2. Android Settings > Accessibility > **Loudio dictation** > on. For an APK
   installed by hand, Android 13 and later may first require App info > menu >
   **Allow restricted settings**.

It reads only the focused field, ignores password fields, and logs nothing said.

Debug builds only: a 16 kHz mono wav at `files/dictation-test.wav` in the app's
data folder replaces the microphone, for emulators without audio.

## Tested on 2026-12-02 (Android 16 emulator, no audio device)

| | |
| :-- | :-- |
| App starts and shows the studio | Pass |
| On-device transcription, `base`, 9.5 s clip | 10.3 s first run, 3.8 s with the model loaded |
| Button appears on a focused field, hides on the home screen | Pass |
| Hold, transcribe (test clip), type into the Contacts app | Pass |
| Silent microphone | Nothing typed |
| Real microphone, real phone | **Not tested** |
| Password fields, web fields, rich text editors | Not tested |

## Known issues

- Not yet proven that a real phone gives the service microphone audio while
  another app is in front.
- Force-stopping the app switches the accessibility service off.
- No screen in the app to turn the service on or check its permissions.
- The button cannot be moved.
- Typing replaces the field's whole text, so formatting in rich editors is lost.
- If the service is destroyed while transcribing, the late result is not handled.
- Google Play restricts apps that use the accessibility API; distribution is
  assumed to be a direct download.
- Not independently reviewed. Review before release: it is a privacy-sensitive
  service.
