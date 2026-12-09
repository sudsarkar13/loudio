# v1.1.0-alpha.1 — Alpha

**For developers and testers.** The first 1.1 prerelease: Loudio becomes a
dictation app. Hold a key in any app, speak, let go, and your words are typed
at the cursor, transcribed on your own computer. 1.1 now moves alpha → beta →
release candidate → stable; expect rough edges, and please report them.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Dictate in any app (macOS).** Hold **fn** (or a chosen key; a second key
  works too), speak, and let go. Press twice quickly for hands-free.
- **The Bar** at the bottom of the screen shows what Loudio is doing, and opens
  on hover to a microphone, Take notes and Paste last dictation.
- **Tones:** Exact, Light, Clearer, Shorter, always punctuated and checked
  against what you said.
- **Editing by voice:** select text and say "make this shorter", "fix the
  grammar", "translate this to Hindi", "fix spelling", or "fix" and a word.
- **A Dictionary that learns.** Fix a misheard word right after dictating; the
  Bar shows what it learned and fixes the same mistake elsewhere in one click.
- **Snippets:** say "my work email", get the address.
- **Notes for calls:** speakers labelled, summary, decisions and action items;
  offered when Zoom, Teams, Meet or FaceTime starts.
- **History** (text only, never audio) and **Transcribe a file**.
- **Models page:** every Whisper and rewriting model Loudio can run, with its
  size, memory, licence and how it fits your computer, plus a suggestion.
- **Automatic updates** in the background, installed only when you ask.

### 🧪 Platforms in this alpha

- **macOS (Apple Silicon):** everything above, tested.
- **Linux (.deb):** the app window (History, file transcription, Dictionary,
  Snippets, Models, Help, Settings) is being tested. Dictation into other apps
  and the Bar are not built for Linux yet.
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
