# Loudio on Android: plan and progress

Android comes after the desktop is confirmed on all three systems: macOS (done),
then Linux, then Windows. Until then Android stays an experiment, and nothing
here is released to users.

**State, 27 December 2026: about 25% done.** The desktop now works on all three systems, so Android
may start. Nothing on the phone has changed since 3 December: the table below still holds, and
phases 1 to 3 are not started. Since then: a first clickable mock-up of the app
(`docs/mockups/android.html`, round button agreed by the owner; the rest waits for their verdict),
and the Android tools set up on the Mac on 13 December. The owner's order: lock the design, then
build on the phone over USB. Chat, Code and the automations are not for Android. Build steps, test results and known issues are in
[ANDROID.md](ANDROID.md).

## The goal

The same promise as the desktop: hold a button, speak, and the words are typed
into whatever app has a text field, transcribed on the phone itself, with no
account and nothing uploaded.

## Done so far

| | Status |
| :-- | :-- |
| Tauri app builds as a 64-bit ARM debug APK (`scripts/build-android.sh`) | Done |
| whisper.cpp linked into the app; `base` model downloaded on first use | Done |
| On-device transcription, tuned for real phones (dot-product and half-precision instructions, fast cores only) | Done: a 9.5 s clip in 7.6 to 8.0 s with `base`, 3.2 to 3.6 s with `tiny`, on a POCO M2 Pro |
| Floating dictation: an accessibility service shows a microphone button on a focused text field; hold, speak, release, and the text is typed there | Done, on the emulator with a test clip |
| Password fields ignored; nothing said is logged | Done |
| Tested on the Android 16 emulator and a POCO M2 Pro (Android 12, MIUI 14) | Done, without a real microphone recording |

Code: `src-tauri/android/` (`DictationService.kt`, `DictationEngine.kt`,
`MainActivity.kt`) and `src-tauri/src/dictation_jni.rs`.

## Not done yet

- Recording from the real microphone through the floating button while another
  app is in front: the open question that decides the whole approach.
- A screen in the app to turn the service on and check its permissions.
- Typing that inserts at the cursor instead of replacing the field's whole text.
- Choosing audio files, translation, updates, and a signed release build.
- The desktop features built since: tones, editing by voice, snippets, the
  Dictionary and learning from fixes, History, the Models page.

## Plan

### Phase 1: prove the core on a real phone

1. Record through the floating button on the POCO M2 Pro with WhatsApp or
   Messages in front. If Android withholds the microphone from a background
   service, switch to a foreground service with a microphone notification, or
   to a keyboard (an input method), which may always use the microphone.
2. Insert at the cursor (`ACTION_SET_TEXT` with the text around the cursor kept,
   or paste) so formatting in rich editors survives.
3. Handle the service being stopped mid-transcription.

Done when: ten real dictations in three apps are typed correctly.

### Phase 2: the app itself

1. A setup screen: microphone, accessibility service, battery optimisation
   (MIUI and others stop background services), each with its status and a
   button to fix it.
2. History, Dictionary and Snippets, sharing the desktop's Rust code.
3. The Light tone (no rewriting model: phones are too small for it at first).
4. Models: `tiny` and `base` by default; the Models page with the phone's
   memory, as on the desktop.

### Phase 3: release

1. A signed release APK, with its own release key kept like the updater key.
2. Distribution by direct download from GitHub Releases. Google Play restricts
   apps that use the accessibility API, so Play is a later decision.
3. A privacy review of the accessibility service before anyone else installs it.
4. Android screenshots in the README.

## Decisions to make later

- Accessibility button or keyboard (input method): depends on Phase 1, step 1.
- Whether the rewriting model ever runs on phones, or tones stay Light only.
- Play Store or direct download only.
