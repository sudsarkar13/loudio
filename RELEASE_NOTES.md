# v1.1.0-alpha.3 — Alpha

**For developers and testers.** Faster, resumable model downloads, a tidier
Linux tray, and fixes to notes and the dictionary.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Faster downloads you can pause (Linux, Windows).** Models download over
  several connections at once. **Pause** keeps what has arrived, even if you quit
  Loudio, and **Resume download** carries on from there.
- **Meeting recordings are kept.** Notes save both sides of a call (about 22 MB
  an hour) until you delete them, so a meeting can be transcribed again or its
  speakers relabelled. The note shows a player and **Delete recording**.

### 🐛 Fixed Bugs & Issues

- **Quit really quits (Linux).** File > Quit and Ctrl+Q no longer just hide
  Loudio in the tray.
- **One tray icon, with its menu (Linux).** The duplicate icon is gone and the
  menu no longer comes up empty.
- **Notes survive a device change.** Connecting Bluetooth headphones mid-call no
  longer loses minutes of a meeting. Your voice is recorded from this computer's
  microphone by default; change it in **Settings → General**.
- **Summaries of long meetings** no longer fail.
- **Dictionary:** no doubled word endings, and file names are not learned.

### 🧪 Platforms in this alpha

- **macOS (Apple Silicon):** dictation in any app, the Bar, notes and file
  transcription.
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
