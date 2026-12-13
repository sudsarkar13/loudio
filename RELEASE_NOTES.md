# v1.1.0-alpha.4 — Alpha

**For developers and testers.** Dictation into any app and the Bar come to
Linux, and notes gain imported recordings, people's names and better speaker
labels.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Dictation into other apps (Linux).** Hold a shortcut (Insert by default),
  speak and let go; the text is pasted where the cursor is, terminals included.
  Escape cancels.
- **The Bar (Linux, GNOME).** Install its small GNOME extension from **Settings**,
  then log out and in once.
- **Edit by voice, learning from fixes, and an offer to take notes when a call
  starts** now work on Linux as well as macOS.
- **A dictation goes on with the last one's sentence (macOS, Linux).** Stop after
  "The meeting is on Monday", add "because the office is closed", and it becomes
  one sentence.
- **Import a recording** on the Notes page: an audio or video file becomes a note
  with a transcript, speakers and a summary.
- **People's names from Google Meet calls**, through a Chrome extension that only
  talks to Loudio on your computer. You can also say how many people spoke, and
  the lines are labelled again.
- **Models page:** a separate Download button, a scoreboard of the rewriting
  models, and Gemma 4 E2B, suggested from 12 GB of memory.
- **Training examples**, off by default: keep dictations to fix, approve and
  export.
- **Import and export** the Dictionary and the Snippets.

### 🐛 Fixed Bugs & Issues

- **Note recordings play on Linux**, where the player only showed "Error".
- **Notes keep up over a fan or hum.** Text came up to 28 seconds late; and a
  note's length is now the recording's.
- **Fewer made-up lines in notes**, such as "Thanks for watching" over typing.
- **Passwords:** a dictation into a password field is never saved in History.
- A spoken **"new line"** is kept in every tone.
- **Transcribe a file** reads `.m4a`, `.aac` and Opus recordings of any length.
- A model chosen on the Models page stays chosen.

### 🧪 Platforms in this alpha

- **macOS (Apple Silicon):** everything above except what is marked Linux.
  Joining sentences is new here and has had little real use yet.
- **Linux (.deb):** dictation needs a desktop with the GlobalShortcuts and
  RemoteDesktop portals, and is tested on GNOME. The Bar is for GNOME only.
  Importing recordings, speaker labels and summaries have had little testing.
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
