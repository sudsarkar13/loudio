# v1.1.0-alpha.5 — Alpha

**For developers and testers.** Correct a note's transcript by voice, use the
same dictation keys and Bar on Linux as on macOS, and lose fewer words.

Stable installs (v1.0.7) are not offered this build. Alpha installs get the next
alpha, beta and finally the stable 1.1 automatically.

## What's Changed

### 🚀 Highlights & Features

- **Correct a note's transcript.** Double-click a line, then type, dictate at the
  cursor, or select words and say them again or say "make this shorter". Loudio
  learns the fix and offers to change the same mistake in the rest of the note.
- **The same dictation keys on Linux as on macOS.** Settings has **Key to hold**
  and **Second key**, and a laptop's fn is shown as fn, not WakeUp.
- **The Bar on GNOME** moves and looks as it does on macOS. Press **Update** next
  to **Bar on GNOME** in **Settings → Dictation**.

### 🐛 Fixed Bugs & Issues

- **Words are no longer lost to the Dictionary.** Now and then one Dictionary
  entry replaced a long stretch of speech, in dictation, notes and files.
- **Switch apps while holding the key (Linux).** Let go during Alt+Tab or in the
  overview, Loudio used to keep listening.
- **Typing works after the screen was locked (Linux).** Before, Loudio could not
  type again until it was restarted.
- **Words added in the middle of a sentence** no longer start a new one.
- Hands-free no longer ends at once when the second tap is held a little long.

### 🧪 Platforms in this alpha

- **macOS (Apple Silicon):** everything above except what is marked Linux.
- **Linux (.deb):** dictation needs a desktop with the GlobalShortcuts and
  RemoteDesktop portals, and is tested on GNOME. The Bar is for GNOME only, and
  letting go of the key while switching apps is noticed only with it. Choosing a
  second key has had little testing.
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
