# v1.1.0-alpha.9 — Alpha

**For developers and testers.** One click now sets up Loudio on a Mac and on Ubuntu,
as it already did on Windows.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **One click sets up Loudio on a Mac.** whisper.cpp and FFmpeg are inside Loudio now.
  **Set up Loudio** downloads only a speech model, turns dictation on and opens Home.
  No Homebrew needed.
- **One click sets up Loudio on Ubuntu.** The `.deb` carries whisper.cpp, with its part
  for the graphics card, and FFmpeg. No apt, snap or terminal needed.
- Tools you installed yourself, with Homebrew, apt or snap, are still used first.
- Nothing is downloaded at the first start before you press a button.
- On macOS, Chat and the rewriting tones get llama.cpp by themselves (17 MB).
- OpenAI Whisper brings its own Python where the computer has none it can use, and
  shows how far its install is, in percent.
- Home says what is left to allow when dictation is on but may not hear you or type yet.

### 🐛 Fixed Bugs & Issues

- On a new Mac, Loudio no longer makes macOS ask to install Apple's developer tools.
- The first dictation on a new Mac or Ubuntu no longer waits for the graphics.
- On macOS 27, Loudio notices that you allowed the microphone and the keyboard, and
  starts again by itself to use them.
- **Allow access** opens the list in System Settings that Loudio is in.
- The Mac's disk image opens without a licence to agree to.
- On a new Ubuntu nothing could be downloaded, because it has no `curl`. The package now
  asks for it.
- On Linux the desktop asks for the key first and for typing after that, not both at
  once, and a no is kept.
- The Bar on GNOME comes back when you install it again after switching it off.
- On Linux, OpenAI Whisper no longer brings 4 GB for NVIDIA cards that are not there.

### ⚠️ Known issues

- **The clean install was tried on one Mac (macOS 27.2.1) and one Ubuntu (26.04.1,
  GNOME 50).** Not tried: macOS 13 to 26, Ubuntu 22.04 and 24.04, other desktops than
  GNOME, and NVIDIA cards. Please report what you find.
- **On macOS 13.0 to 13.2, Chat and the rewriting tones do not start:** the llama.cpp
  they use needs macOS 13.3.
- **This is the first update of Windows from inside Loudio.** If it fails, download the
  setup file below and open it; your settings and History stay.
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
- **Windows (64-bit):** set up with one click, as in alpha.8.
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
