# v1.1.0-alpha.8 — Alpha

**For developers and testers.** The first Loudio for Windows, beside macOS and Ubuntu.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Loudio for Windows.** Dictation in any app, the Bar, notes with the computer's
  sound, Chat, Code and the Models page. Hold right Ctrl, speak, let go.
- **One click sets it up (Windows).** The setup file asks nothing and opens Loudio.
  One button there gets everything Loudio needs, turns dictation on and opens Home.
  Nothing has to be installed first.
- **Any key can be the dictation key.** Settings → General → Add a shortcut key shows
  the keys as you press them: one, or up to three together.
- **Long dictations are kept.** Loudio waits longer for a long one. If it gives up,
  the recording is in History.
- **A sidebar you can drag** wider or narrower. It keeps its width.
- **Chat gets its model with one button,** without a visit to the Models page.

### 🐛 Fixed Bugs & Issues

- Settings and History are there at once when Loudio opens. Before, a setting changed
  in the first seconds could be lost.
- Choosing another rewriting model while one loads no longer ends in a timeout.
- Two fingers past the end of a page no longer move the whole app.

### ⚠️ Known issues

- **Windows was tried on one PC with Windows 11.** Not tried there: a real call,
  editing by voice, learning from fixes, opening at login, and a PC that never had
  developer tools. Please report what you find.
- **The setup file for Windows is not signed,** so Windows warns once. How to go on is
  under Install below.
- **The new dictation keys and the sidebar were not tried on macOS or Linux yet.**
- **Large booking sites are not reliable yet.** Check every detail before you pay.
- **Use the Standard model (Gemma 4 E2B) for Chat and Code.** Quick (Qwen2.5 1.5B)
  is for questions only.
- **On Linux, dictation is slower while a chat is answering.**

### 🧪 Platforms in this alpha

- **Windows (64-bit):** new. Later alphas arrive through Loudio's own update.
- **macOS (Apple Silicon):** builds and passes the automatic tests, but **nobody has
  used Chat, Code or the browser on a Mac yet**.
- **Linux (.deb):** for Ubuntu with GNOME. Dictation needs a desktop with the
  GlobalShortcuts and RemoteDesktop portals, and the Bar is for GNOME only.
- **Android:** not part of these downloads.

One-click setup for macOS and Linux comes in a later alpha.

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
