# v1.1.0-alpha.10 — Alpha

**For developers and testers.** Meeting notes you can listen to and keep.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Save a meeting's recording to Downloads.** It is named after the note. **Save to
  Downloads** has both voices in both ears; **Save split** keeps your voice on the left
  and the call on the right, to study each side apart.
- **Write the summary again** is there on every finished note, not only after a
  correction.

### 🐛 Fixed Bugs & Issues

- A meeting's recording plays with both voices in both ears. Before, your voice was only
  on the left and the call only on the right.
- A number typed after a dictated word, such as "Clothing" made "Clothing668", is no
  longer learned as a fix in the Dictionary.

### ⚠️ Known issues

- **The new buttons on a note were not tried in the app yet:** saving to Downloads,
  saving split, and writing the summary again. Please report what you find.
- **The clean install was tried on one Mac (macOS 27.2.1) and one Ubuntu (26.04.1,
  GNOME 50).** Not tried: macOS 13 to 26, Ubuntu 22.04 and 24.04, other desktops than
  GNOME, and NVIDIA cards. Please report what you find.
- **On macOS 13.0 to 13.2, Chat and the rewriting tones do not start:** the llama.cpp
  they use needs macOS 13.3.
- **The setup file for Windows is not signed,** so Windows warns once. How to go on is
  under Install below.
- **Large booking sites are not reliable yet.** Check every detail before you pay.
- **Use the Standard model (Gemma 4 E2B) for Chat and Code.** Quick (Qwen2.5 1.5B)
  is for questions only.
- **On Linux, dictation is slower while a chat is answering.**

### 🧪 Platforms in this alpha

- **macOS (Apple Silicon):** set up with one click. **Nobody has used Chat, Code or
  the browser on a Mac yet.**
- **Linux (.deb):** for Ubuntu with GNOME, set up with one click. Dictation needs a
  desktop with the GlobalShortcuts and RemoteDesktop portals, and the Bar is for GNOME
  only.
- **Windows (64-bit):** set up with one click; updates arrive through Loudio itself.
- **Android:** not part of these downloads.

### 🔐 First run on macOS

1. Drag Loudio into **Applications** and open it from there, not from the disk
   image.
2. Loudio is signed with its own certificate rather than notarized by Apple, so
   macOS blocks the first launch. On macOS 15 and later: close the warning, open
   **System Settings → Privacy & Security**, click **Open Anyway** next to
   Loudio, and confirm. On macOS 13 and 14: right-click Loudio, choose **Open**,
   then **Open** again.
3. Press **Set up Loudio**. It downloads the speech model (488 MB) and opens Home.
   Home's **Allow access** then has macOS ask once each for **Microphone**,
   **Input Monitoring** and **Accessibility**. Updates keep these permissions.
4. If pressing fn also opens the emoji picker, set **Press 🌐 key to** to
   **Do Nothing** in **System Settings → Keyboard**, or choose another key.
