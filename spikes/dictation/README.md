# Dictation experiment

Throwaway code, not part of the app. It answers two questions before the real
feature is built:

- **A.** Does native recording work with no window and no webview?
- **B.** Can a signed build detect `Fn`, paste into other apps, and keep those
  permissions after an update?

## Results (2026-12-01, M1 8 GB, ad-hoc signed, `small` model)

| Question | Result |
| :-- | :-- |
| Record with no window | **Pass** |
| Detect `Fn` hold and release | **Pass** |
| Paste into the focused field | **Pass** (target app not recorded) |
| Release to paste | 1.6 s for a 3.6 s clip, 2.1 s for a 15.8 s clip |
| Audio missing at the start | 83 to 397 ms across six clips |
| Paste in several kinds of app, clipboard restore | Not checked |
| Permissions survive an update | Not tested (needs the real certificate) |
| Windows, Linux | Not run. Windows type-checks (`x86_64-pc-windows-gnu`) |

Lessons for the real app:

- The event tap is created even without Input Monitoring, so check permissions
  explicitly instead of trusting a working listener.
- Accessibility takes effect only after a restart, and had to be added by hand
  with **+** after `tccutil reset`.
- A failed paste loses the transcript here. The app must keep it and offer
  paste-last.
- Open the mic as early as possible; the start of speech is clipped.

## macOS

Needs `ffmpeg`, `whisper-cli` and Loudio's `small` model. Quit Wispr Flow first:
it listens to `Fn` too. Needs a keyboard with `Fn` (Apple keyboards).

```bash
./bundle.sh
```

```bash
open target/LoudioSpike.app
```

```bash
tail -f ~/Library/Logs/loudio-spike.log
```

Grant **Input Monitoring**, **Accessibility** and **Microphone** to LoudioSpike in
System Settings > Privacy & Security, then quit and open it again. It has no
window and no Dock icon. To quit:

```bash
pkill -f LoudioSpike
```

### Test A and the first half of B

Click into any text field, hold `Fn`, speak, release.

| Check | Pass |
| :-- | :-- |
| Log shows `listening`, then `recording` when `Fn` is held | |
| `captured` line has a peak well above 0.001 | |
| Text appears in the field you were in | |
| Previous clipboard text is back afterwards | |
| Works in a browser, a code editor, a terminal and a chat app | |
| `first_sample_ms` (audio lost at the start of speech) | note it |
| `transcribed ...ms after release` | note it |

If `Fn` opens the emoji picker or switches input source, set System Settings >
Keyboard > "Press fn key to" to "Do Nothing" and note that it was needed.

### Test the second half of B: permissions across an update

Permissions are tied to the signature. Ad-hoc signing (the default) is expected
to lose them on every rebuild, so use a real certificate. Import the Loudio
self-signed certificate into your keychain (`docs/SELF_SIGNED_CODESIGNING.md`),
then:

1. `SIGN_IDENTITY="<certificate name>" ./bundle.sh`, open, grant, test.
2. `pkill -f LoudioSpike`, run the same build command again (a new build number),
   open it.
3. **Pass:** the start line still shows `accessibility=true
   input_monitoring=true` and dictation works without granting anything.

## Windows and Linux

Capture and paste only: Enter in the terminal stands in for the hotkey. Set
`LOUDIO_SPIKE_MODEL` to a ggml model file and have `ffmpeg` and `whisper-cli` on
`PATH`. After the second Enter you have 3 seconds to click into a text field.

```bash
cargo run --release
```

Linux needs the ALSA development package (`libasound2-dev`) and, for `enigo`,
`libxdo-dev`. Expect paste to fail on Wayland; record what happens.

## Known limits

- Android is not covered: the clipboard crate does not build for it. Android
  needs a different design (see `docs/DICTATION_ROADMAP.md`).
- Linux and FreeBSD were not type-checked here (system libraries are missing for
  cross-compiling).
- Only clipboard *text* is restored.
- Pressing `Fn` again while a clip is still being transcribed is not handled.
