# v1.1.0-beta.1 — Beta

Loudio now types where you are working: hold a key in any app, speak, let go,
and the words appear at your cursor. Everything is still transcribed on your
Mac; nothing is uploaded. This is a beta: expect rough edges, and please report
them.

## What's Changed

### 🚀 Highlights & Features

- **Dictate in any app (macOS).** Hold **fn**, speak, and let go. Press it twice
  quickly to keep recording hands-free; Escape cancels. Keyboards without an fn
  key can use Right Option, Right Command or Right Control instead.
- **Mixed languages.** With Auto Detect, each phrase is kept in the language it
  was spoken in, so you can move between, say, Hindi and English if you pause
  briefly when you switch.
- **A new layout.** Home, History, Dictionary, Snippets, Tone and Settings
  replace Studio and compact mode.
- **History** keeps the text of what you dictate (never the audio), and
  **Transcribe a file** puts an audio file's text there too.
- **Dictionary and Snippets.** Teach Loudio names and terms it mishears, and
  say a short phrase to type saved text.
- **Setup in the main window,** with real progress: package installs show what
  they are doing, and the speech model download shows megabytes and resumes
  after a dropped or changed connection.
- **Automatic updates.** Loudio checks on launch and once a day, downloads a new
  version in the background and installs it only when you click **Restart to
  update**. Turn it off in **Settings → System**. Snap installs keep updating
  through the Snap Store.

### 🔐 First run on macOS

1. Drag Loudio into **Applications** and open it from there, not from the disk
   image.
2. Loudio is signed with its own certificate rather than notarized by Apple, so
   macOS blocks the first launch. On macOS 15 and later: close the warning, open
   **System Settings → Privacy & Security**, click **Open Anyway** next to
   Loudio, and confirm. On macOS 12 to 14: right-click Loudio, choose **Open**,
   then **Open** again.
3. In **Settings → Dictation**, turn on **Dictate in any app** and click
   **Allow access**. macOS asks once for each:
   - **Microphone**, to hear you;
   - **Input Monitoring**, to see the key you hold;
   - **Accessibility**, to type the text at your cursor.

   Dictation starts as soon as access is given. Updates keep these permissions.
4. If pressing fn also opens the emoji picker, set **Press 🌐 key to** to
   **Do Nothing** in **System Settings → Keyboard**, or choose another key.

### ⚠️ Beta testers

Beta installs are offered each new beta automatically, and then the final
1.1.0.

### 🧪 Not in these downloads

Android and Windows are being worked on in the source repository and are not
part of this release. Dictation into other apps is macOS-only for now; Linux
gets the new layout, History and file transcription.
