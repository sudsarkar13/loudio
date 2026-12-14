# v1.1.0-alpha.6 — Alpha

**For developers and testers.** Chat and Code: ask questions, write documents and
change small projects with a model that runs on your own computer, with a browser
beside it.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Chat.** Ask questions, ask about your meeting notes, and have letters, lists
  and pages written. No account and no internet.
- **Code.** Open a folder and say what to change. Each change is shown line by line,
  waits for your OK, and can be undone.
- **A browser beside a task.** Loudio can search and fill in forms with its own blue
  cursor. It asks before each new site and before anything is sent. Signing in,
  codes and paying are always left to you.
- **Notes on a page.** Point, draw and write on a page you are making, and add the
  notes to your message. Start the project's dev server from the same place.
- **A new top row** with the sidebar, back, forward, and icons for Voice, Chat and
  Code. On the Mac, a full menu bar: File, Edit, View, Go, Developer, Window, Help.

### 🐛 Fixed Bugs & Issues

- Loudio no longer contacts huggingface.co before every dictation, which took
  seconds on a slow connection.

### ⚠️ Known issues

- **Large booking sites are not reliable yet.** On a small test site 9 of 10
  bookings were right, but on real travel sites Loudio found the trains in only 1 of
  8 searches. A fix is in this version and was not tried yet. Check every detail
  before you pay.
- **Use the Standard model (Gemma 4 E2B) for Chat and Code.** Quick (Qwen2.5 1.5B)
  is for questions only: it did 4 to 6 of 12 small jobs.
- **On Linux, dictation is slower while a chat is answering:** 11 to 19 seconds
  instead of 5 to 7 on the test laptop.

### 🧪 Platforms in this alpha

- **Linux (.deb):** Chat, Code, the browser and dev servers were tried on Ubuntu 26.04
  with GNOME. The new menus and shortcuts had little testing. Dictation needs a
  desktop with the GlobalShortcuts and RemoteDesktop portals, and the Bar is for
  GNOME only.
- **macOS (Apple Silicon):** the same features. They build and pass the automatic
  tests, but **nobody has used Chat, Code, the browser or the new window on a Mac
  yet**. Please report what you find.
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
