# v1.1.0-alpha.7 — Alpha

**For developers and testers.** Chat and Code now show what they do, step by step,
and Loudio feels quicker on Linux.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **See the work.** In Chat and Code, steps are ticked off in a list while Loudio
  works and fold to one line when it is done.
- **What changed, in one card.** Each file with its lines added and taken out, and
  one Undo for all of them.
- **Buttons under each answer:** copy it, put it in the message box, pin it as a
  chapter, have it read aloud, or ask about it in a side chat.
- **A menu on Linux.** The button with three lines at the top left holds File, Edit,
  View, Go, Developer, Window and Help, with Settings, About and Quit.
- **Print Screen while you hold fn (Linux).** On laptops where it does nothing,
  Settings → General shows a Fix button.
- Lighter icons in the top row, and softer movement of menus, panels and pages.

### 🐛 Fixed Bugs & Issues

- On Ubuntu, apps open from the dock while the dictation key is held.
- Text copied from a chat keeps the numbers and dots of its lists.
- On Linux, pages no longer stall the first time they open, and text is level with
  the cursor and the icons.
- The compressed large-v3-turbo speech model can be downloaded, chosen and deleted.

### ⚠️ Known issues

- **The new parts of Chat and Code were tried with sample data, not with a model.**
  Please report what you find.
- **Large booking sites are not reliable yet.** In the last test Loudio found the
  trains in 1 of 8 searches. Check every detail before you pay.
- **Use the Standard model (Gemma 4 E2B) for Chat and Code.** Quick (Qwen2.5 1.5B)
  is for questions only.
- **On Linux, dictation is slower while a chat is answering.**

### 🧪 Platforms in this alpha

- **Linux (.deb):** for Ubuntu with GNOME. Dictation needs a desktop with the
  GlobalShortcuts and RemoteDesktop portals, and the Bar is for GNOME only. The dock
  fix is in the Bar's extension: if Settings → Dictation shows **Update** beside
  **Bar on GNOME**, press it, then log out and back in once.
- **macOS (Apple Silicon):** builds and passes the automatic tests, but **nobody has
  used Chat, Code or the browser on a Mac yet**.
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
