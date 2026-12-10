# v1.1.0-alpha.2 — Alpha

**For developers and testers.** Mostly fixes for Linux, from testing
v1.1.0-alpha.1 on Ubuntu. Nothing changes in how Loudio works on macOS.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Get the rewrite engine from the app (Linux).** Open **Models**, and under
  **Rewriting** click **Download 37 MB**. Clearer and Shorter then need only a
  rewrite model, downloaded on the same page. No more installing llama.cpp by
  hand.

### 🐛 Fixed Bugs & Issues

- **Only one Loudio runs (Linux, Windows).** Opening it again shows the window
  you already have, so two copies can no longer overwrite each other's settings
  and history.
- **No more Mac-only text on Linux.** Settings, Help, Home, History, Tone and
  About no longer mention **fn** or the Bar, and switches that did nothing are
  gone.

### 🧪 Platforms in this alpha

- **macOS (Apple Silicon):** dictation in any app, the Bar, notes and file
  transcription, tested.
- **Linux (.deb):** file transcription, notes, History, Dictionary, Snippets,
  Tone and Models. Dictation into other apps and the Bar are not built for Linux
  yet.
- **Windows and Android:** not part of these downloads.

### 🔐 First run on macOS

1. Drag Loudio into **Applications** and open it from there, not from the disk
   image.
2. Loudio is signed with its own certificate rather than notarized by Apple, so
   macOS blocks the first launch. On macOS 15 and later: close the warning, open
   **System Settings → Privacy & Security**, click **Open Anyway** next to
   Loudio, and confirm. On macOS 13 and 14: right-click Loudio, choose **Open**,
   then **Open** again.
3. In **Settings → Dictation**, click **Allow access**. macOS asks once each for
   **Microphone**, **Input Monitoring** and **Accessibility**. Updates keep
   these permissions.
4. If pressing fn also opens the emoji picker, set **Press 🌐 key to** to
   **Do Nothing** in **System Settings → Keyboard**, or choose another key.
