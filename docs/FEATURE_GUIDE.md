# Loudio feature guide

Everything Loudio does, how each part behaves, how it looks and moves, and which
code does it. It is the reference for building the same feature the same way on
macOS, Linux, Windows and Android.

- **Describes:** the `main` branch on 19 December 2026, released as v1.1.0-alpha.10.
- **Short list:** [FEATURES.md](FEATURES.md) is the checklist. This is the detail.
- **Source of truth:** the code. Times, limits and messages below were read from
  it. If the two disagree, the code is right and this guide needs a fix.

## Contents

1. [How to read this guide](#1-how-to-read-this-guide)
2. [What works on each system](#2-what-works-on-each-system)
3. [How Loudio is built](#3-how-loudio-is-built)
4. [Dictation in any app](#4-dictation-in-any-app)
5. [From sound to text: the steps](#5-from-sound-to-text-the-steps)
6. [Languages and translation](#6-languages-and-translation)
7. [Transcribe a file in History](#7-transcribe-a-file-in-history)
8. [Notes for calls and meetings](#8-notes-for-calls-and-meetings)
9. [Import a recording into Notes](#9-import-a-recording-into-notes)
10. [Spelling: learning, hints and fixes](#10-spelling-learning-hints-and-fixes)
11. [Dictionary](#11-dictionary)
12. [Snippets](#12-snippets)
13. [Tones](#13-tones)
14. [Editing selected text by voice](#14-editing-selected-text-by-voice)
15. [Punctuation and layout by voice](#15-punctuation-and-layout-by-voice)
16. [The Bar](#16-the-bar)
17. [The menu bar icon and its menu](#17-the-menu-bar-icon-and-its-menu)
18. [The app menu and shortcuts](#18-the-app-menu-and-shortcuts)
19. [Home and History](#19-home-and-history)
20. [Models](#20-models)
21. [Training examples](#21-training-examples)
22. [Settings: every setting](#22-settings-every-setting)
23. [System Readiness](#23-system-readiness)
24. [Updates and installing](#24-updates-and-installing)
25. [Help and About](#25-help-and-about)
26. [Privacy and what is stored](#26-privacy-and-what-is-stored)
27. [Design and animation](#27-design-and-animation)
28. [What happens when: every scenario](#28-what-happens-when-every-scenario)
29. [Every code file, and how it behaves on the Mac](#29-every-code-file-and-how-it-behaves-on-the-mac)
30. [What does not work yet](#30-what-does-not-work-yet)
31. [Screenshots still needed](#31-screenshots-still-needed)
32. [Adding a feature](#32-adding-a-feature)
33. [Chat and Code](#33-chat-and-code)
34. [Hindsight](#34-hindsight)

---

## 1. How to read this guide

Each feature has the same parts: purpose, where it is, steps, behaviour, settings,
what is stored, a platform table, the source files, and how to check it.

**Words in the platform tables**

| Word | Means |
| :-- | :-- |
| Works | Built, and used on that system |
| Built, untested | The code is there and compiles; nobody has confirmed it on a real computer |
| Partly | Some of it works; the note says what is missing |
| Not built | No code for it on that system |

**Settings** are written as `key` = default. They live in `settings.json`
([section 26](#26-privacy-and-what-is-stored)).

**The pictures.** Most are Loudio's own pages and Bar, built from this commit and
opened in a browser with invented text, because the real History, Notes and
Dictionary hold private content. Animation frames were held at an exact time. They
were compared with the running Mac app (the Notes page and the Bar at rest), which
looks the same. Two things differ: the app's own title bar is not shown, and the
audio player and drop-downs look as Chrome draws them. Pictures named `linux-…`
show the Linux wording, not a Linux screen. Nothing in a picture is a real person
or meeting.

---

## 2. What works on each system

| Feature | macOS (Apple Silicon) | Linux (GNOME) | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Package | `.dmg` | `.deb`, snap | Installer, from v1.1.0-alpha.8 on | Debug APK, built by hand |
| App window | Works | Works | Works, tried on Windows 11 | Last built 2 December, with an older screen |
| Dictation, hold and hands-free | Works | Works | Works, both tried with a voice | Partly: a floating button |
| Cancel with Escape or another key | Works | Escape works with the Bar on GNOME; another key is not told | Built, untested | Not built |
| A second dictation key | Works | Works | Works | Not built |
| Any key, or two or three together, as the dictation key | Built, untested | Built, untested | Works: tried with fn, left Alt, left Ctrl + Space and the Windows key | Not built |
| Continue the text around the cursor | Works | Works with the GNOME extension; in terminals and LibreOffice, only straight after a dictation | Built, untested | Partly: only a space |
| The Bar | Works | Works | Works | Not built |
| Learning from fixes, learned card | Works | Works, not in terminals | Built, untested | Not built |
| Editing selected text by voice, "fix spelling" | Works | Works, not in terminals | Built, untested | Not built |
| Dictionary, Snippets, spoken punctuation | Works | Works | Built, untested (files and notes) | Partly: the shared rules run on each result; untested there |
| Tones: Exact, Light | Works | Works | Works | Partly: the shared rules run; untested |
| Tones: Clearer, Shorter | Works | Works | Works | Not built |
| Languages and translation | Works | Works; translation is untested | Works; translation is untested | Partly: untested there |
| History | Works | Works | Works | Last built 2 December, with an older screen |
| Transcribe a file | Partly: [format limits](#7-transcribe-a-file-in-history) | Partly: same limits | Works, tried with a `.wav` | Not built |
| Notes: microphone and call sound | Works | Works, tried on a short live call | Works: the computer's sound was tried | Not built |
| Import a recording | Works | Built, untested | Works, tried with a `.wav` | Not built |
| Correct a note's lines, learn from them | Works | Works | Built, untested | Not built |
| Correct a note's lines by voice | Works | Works | Built, untested | Not built |
| Speaker labels | Works | Built, untested (64-bit Intel and AMD only) | Works: two voices told apart | Not built |
| Names from Google Meet | Works, tried on a short live call | Built, untested | Built, untested | Not built |
| Offer to take notes in a call | Works (macOS 14 or later) | Works, with the GNOME extension | Built, untested | Not built |
| Summaries | Works | Built, untested | Works | Not built |
| The window's own top row, back and forward | Works | Works, tested on GNOME | Works, tried on Windows 11 | Not built |
| Chat, with documents | Partly tried: it answers; no document was made yet | Works, with Gemma 4 E2B | Works, with Gemma 4 E2B | Not built |
| The computer: looking, cleaning, closing programs | Works, tried in a test copy | Works | Built, untested | Not built |
| Admin mode | Built, untested in the installed app | Built, untested in the installed app | Not built | Not built |
| Memory | Works, tried in a test copy | Works | Built, untested | Not built |
| Read aloud | Built, untested | Built, untested | Built, untested | Not built |
| Code: projects, files, changes with your OK, undo | Built, untested | Works, with Gemma 4 E2B | Works, with Gemma 4 E2B | Not built |
| Browser in Code, with notes on pages | Built, untested | Works by hand; Loudio using it works on a small site, [not yet on large ones](#still-open) | Works by hand; Loudio using it works on a small site | Not built |
| Dev servers | Built, untested | Works | Works | Not built |
| Models, in Settings | Works (no Pause) | Works, with Pause | Works, with Pause | Not built |
| Tray icon and menu | Works | Works | Built, untested | Not built |
| Open at login | Works | Works (not the snap) | Built, untested | Not built |
| Updates from inside the app | Works | Works (`.deb`) | Works | Not built |
| Training examples | Works | Works | Built, untested | Not built |
| System Readiness | Works | Works | Works | Not built |
| Hindsight | Built; the page and posting were tried in a test copy against a stand-in for GitHub, not with a real voice, chat or GitHub | Works; tried on 29 December 2026, with signing in, posting and taking back on GitHub | Built, untested | Not built |

The detail, and what to build next on each, is in
[section 30](#30-what-does-not-work-yet).

---

## 3. How Loudio is built

One Tauri v2 app. Rust does the work; a Next.js page, exported as static files,
is the window. No server and no account.

```text
key held ──> Rust records the microphone ──> whisper-cli (speech to text)
                                                   │
        Dictionary fixes, clean-up, tone, punctuation, snippets
              │ (tones and marks: llama-server, a local model)
              v
   pasted where the cursor is ──> History (text) ──> watch for a fix to learn
```

| Part | What it is | Started |
| :-- | :-- | :-- |
| Main window | `app/page.tsx`, 1200 × 820 points, see-through background, dark | With the app; hidden until asked for on macOS |
| The Bar | `app/bar/page.tsx`, a second window, 380 × 280 points | macOS only, when dictation starts. On GNOME a shell extension draws it |
| Dictation worker | One thread that owns the recorder and the gesture rules | When dictation is switched on and allowed |
| Speech engine | `whisper-cli` from whisper.cpp, a new process for each job | Each dictation, file or note piece |
| Rewriting engine | `llama-server` from llama.cpp on `127.0.0.1`, a free port, one request at a time, 4,096 tokens. While a [chat](#33-chat-and-code) is used: two, with more room | When a tone or punctuation needs it; kept loaded |
| Speaker engine | `sherpa-onnx`, a process | After a note ends |
| Audio conversion | `ffmpeg`, a process | Files, imports, and saving a note's recording |
| Python engine | `openai-whisper` in a private environment | Only if whisper.cpp fails, or for translation into a language other than English |

**Page and Rust talk in two ways.** The page calls commands (the list is in
`src-tauri/src/lib.rs`); Rust sends events:

| Event | Says |
| :-- | :-- |
| `dictation://state` | What the Bar shows: state, locked, message |
| `dictation://level` | Loudness, 0 to 1, about every 60 ms while listening |
| `dictation://learned` | A fix was saved to the Dictionary |
| `models://chosen` | A model was chosen on the Models page and saved |
| `dictation://key` | Linux: the shortcut went down or up |
| `bar://hover`, `bar://tip`, `bar://offer`, `bar://learned` | The Bar: pointed at, a tip, a call offer, a learned card |
| `notes://recording`, `notes://changed` | Notes started or stopped; a note changed |
| `notes://problem` | Notes could not be started from the tray, and why. The Notes page shows it |
| `notes://speakers-download`, `rewrite://download`, `readiness-progress`, `runtime-bootstrap-progress`, `transcription-progress` | Progress of a download, an install or a transcription |
| `history://changed`, `examples://changed` | A list changed |
| `app://navigate` | The tray menu asks the window for a page |

**Order at start** (`src-tauri/src/lib.rs`): settings and the runtime folder are
carried over from older versions, settings are read, dictation starts, the
rewriting model starts if wanted, unfinished notes are recovered, the call watcher
starts, the tray appears, and the window shows unless Loudio was opened at login.

---

## 4. Dictation in any app

**Purpose.** Speak instead of typing. The words go where the cursor is, in any app.

**Where.** Everywhere. Switch it on in Settings → Dictation → **Dictate in any
app**. The key and the permissions are in Settings → **General**.

![The Bar during one dictation, in order](screenshots/guide/flow-dictation.png)

### Steps

1. Click in a text field.
2. Hold the key (`fn` on a Mac, `Insert` is suggested on Linux), speak, let go.
3. The text appears at the cursor.

**Hands-free:** press the key twice quickly, talk without holding, press once to
finish. Or click the microphone on the Bar and click the Bar to finish.

### The gesture rules

The same on every system, in `src-tauri/src/dictation/machine.rs`. Time is passed
in, so every rule has a test (20 of them).

| You do | Loudio does |
| :-- | :-- |
| Hold 250 ms or longer, then let go | Records, then transcribes |
| Let go sooner than 250 ms | A tap: nothing is recorded |
| Press again within 450 ms of letting go of a tap | Hands-free: keeps recording |
| Press once while hands-free | Finishes and transcribes |
| Press any other key while holding | macOS: cancels, so shortcuts with the key still work. Linux: nothing, so you can switch apps with Alt+Tab |
| Switch to another app while holding | It goes on, and the text goes to the app in use when it is ready |
| Press other keys while hands-free | Nothing: you can type while it listens |
| Press Escape while recording | Cancels. Linux needs the Bar on GNOME, and the app in use does not get that Escape. While a shortcut with Alt or Super in it is held, the desktop uses Escape itself |
| Type between two taps | They are not a double tap |
| Record for 20 minutes | Stops by itself and transcribes |
| Press the key while the last one is still working | Ignored until it is done |
| Click the Bar's microphone | Starts hands-free; a second click finishes |
| The screen locks or the Mac sleeps while holding | Two checks in a row (about 120 ms) without the key count as letting go |
| macOS switches the key listener off | It is switched on again and the recording is dropped |

### Recording

- Dictation records from the **system's default microphone**. The notes
  microphone setting does not change it.
- macOS: `cpal` opens the input in its own format, mixes to mono, and the clip is
  resampled to 16 kHz when it ends.
- Linux: `pw-record`, or `parec` if that is missing, is asked for 16 kHz mono.
  Everything under 80 Hz is filtered out, because a sound chip waking up buries
  the first words. Recording goes on for 200 ms after the key is let go.
- The audio is a temporary file, `dictation-<id>.wav`, deleted right after it is
  transcribed. Any left by a crash are deleted when dictation next starts.

### When nothing is typed

| Cause | Limit | The Bar says (3.5 s, red border) |
| :-- | :-- | :-- |
| No microphone | | "No microphone was found." |
| The microphone gives silence | Loudest sample under 0.001 | "No sound came from the microphone. Check that Loudio may use it." (Linux: "Check that it is not muted.") |
| Too short | Under 0.25 s of sound | "That was too short to hear." |
| No voice in it: a hum, a cough, a pause | Under 0.12 s that sounds like a voice | "Nothing was heard." |
| Whisper made it up ("Thank you.") | Under 0.35 s of voice and a known silence phrase or a lone Dictionary word | "Nothing was heard." |
| Empty result | | "Nothing was recognised." |
| Stuck, or very slow | 3 minutes, and 3 times as long as was spoken | "This is taking long. You can dictate again." |
| A crash inside the job | | "Something went wrong. Try again." |

A dictation that is ready after that limit is not typed, because the cursor may be elsewhere by then. It is
kept in History, if history is on, and for **Paste last dictation** unless another was dictated meanwhile. The
Bar then says "The long dictation is ready. Use Paste last dictation.", but not while it is listening or
working. One into a password field, or one that was running when dictation was switched off, is dropped.

"Sounds like a voice" means 20 ms frames at least 1.3 times louder than the
recording's own quiet fifth, and above a small fixed level
(`src-tauri/src/speech.rs`).

### Typing the result

1. The text around the cursor is read: up to 600 characters before and 40 after on
   macOS; 400 before on GNOME. Never from a password field. On GNOME some apps do not
   tell: terminals and LibreOffice never do, and Text Editor does not say that a paste
   changed its text. There Loudio goes by what it typed last (`linux/field.rs`), as long
   as it was in the same window, under 3 minutes ago, and no key or mouse button was
   pressed since.
2. The text is fitted to it (`fit_to_context` in `vocabulary.rs`):
   - a space is added in front after a word or a mark, not after a space, a line
     break, an opening bracket or quote, or `/ @ # -`;
   - in the middle of a sentence the first letter becomes small, unless the word is
     "I", an acronym, a name like iPhone, in your Dictionary, or already written
     with a capital before the cursor;
   - at the start of a sentence it becomes a capital;
   - the full stop at the end goes if more of the sentence follows the cursor, and
     a space is added before the next word. So does one in front: the Clearer and Shorter
     rewrites see only what is before the cursor, and may end that sentence first;
   - a dictation that goes on with the last one's sentence joins it: "The meeting is on
     Monday." and then "because the office is closed" become one sentence. Loudio
     presses Backspace to take off the full stop, within 3 minutes and only after its own
     dictation: macOS reads that it is still what is before the cursor, and joins nothing
     in an app that does not show its text; GNOME goes by the window and that nothing was
     pressed since. It joins when the last one stopped
     halfway ("… and.", "…"), or the new one starts with a word such as "because",
     "and", "which", "when" or "at" and is no sentence of its own ("When you get there,
     call me" is). Where that is not clear, nothing is joined (`marks_to_join` in
     `vocabulary.rs`). English only, except after "…".
3. It is pasted: ⌘V on macOS, Ctrl+V on Linux, Shift+Insert in a Linux terminal. Terminals have their own
   paste keys and people change them, but seldom Shift+Insert. It pastes the selection in most of them, so
   the text is made the selection too.
4. The old clipboard comes back.

| Clipboard | macOS | Linux |
| :-- | :-- | :-- |
| What is put back | Text only. An image or file that was copied is lost | Text, HTML, RTF, file lists, one picture; up to 64 MB |
| When | Once the dictation is seen in the field, looked for up to 3 s | Once the app has read it, waited for up to 5 s |
| If that cannot be told | The dictation stays on the clipboard | The same, but after a terminal the old clipboard comes back |
| If you copied something meanwhile | Yours stays | Yours stays |
| Clipboard history apps | Show the dictation, except in password fields | Depends on the desktop |

If macOS Accessibility is not allowed, the text is left on the clipboard and the
Bar says "Loudio may not type for you yet: press Allow access in its window. The text is on the
clipboard."

### Permissions

| System | Asked for | Why |
| :-- | :-- | :-- |
| macOS | Microphone | To hear you |
| macOS | Input Monitoring | To see the key. Only "the key", "Escape" or "another key" is noted, never which letter, except in the window where you choose a key |
| macOS | Accessibility; from macOS 27 on called Device Control and Data Access | To paste, to read the field for spacing and learning, and to keep a chosen key that writes, such as Space, from writing |
| Linux | Global shortcut (desktop dialog) | To see the key pressed and let go |
| Linux | Remote input with clipboard (desktop dialog) | To press Ctrl+V |

GNOME ends the remote input of every app when the screen is locked, or when "stop" is pressed in the
top bar. What was allowed still stands, so the next dictation sets it up again, without a dialog, and is
typed. It is not set up sooner: GNOME refuses it while the screen is locked, and "stop" may have been meant.

**Allow access** (Home, and Settings → General) asks for each in turn. On macOS it

1. has macOS ask for the microphone, and goes on as soon as that is answered, or after five minutes;
2. opens System Settings at the list that Loudio is in and is switched off, Accessibility first;
3. looks every 2 s, for ten minutes, and opens the next list once one is given;
4. at the end starts Loudio again if it has to, or else brings its window back. Not while notes are being taken.

**What macOS 27 does differently**, found on 27.2.1:

- Accessibility is called **Device Control and Data Access**, and covers seeing the key. Input Monitoring is not needed
  with it. While it is off, macOS asks nothing about the keyboard, and Loudio is not in the Input Monitoring list.
- A program that runs goes on getting the answers from when it started: "no", also after the person said yes. So Loudio
  asks with a copy of itself, `loudio --say-access`, which says what is allowed at that moment and ends (0.06 s).
- The microphone is asked for with `requestAccessForMediaType`. When a recording made macOS ask instead, Loudio was
  never told of the answer, and waited.

If macOS also uses `fn` ("Press 🌐 key to" is not "Do Nothing"), Home and Settings say so, with a button to Keyboard
settings.

![Dictation keys and access, in Settings → General](screenshots/guide/settings-general-2.png)

### Settings

| Setting | Key = default | Effect |
| :-- | :-- | :-- |
| Dictate in any app | `dictationEnabled` = off | Everything here |
| Key to hold | `dictationKey` = `fn` | One key, or two or three together, such as `AltLeft` or `ControlLeft+Space`. On Windows `fn` stands for right Ctrl |
| Second key | `dictationKey2` = `none` | Another key that does the same |
| Both on Linux | Kept by the desktop | Loudio asks the desktop for the keys chosen. The desktop may show its own window to agree to them, and has the last word |
| Keep dictation history | `keepHistory` = on | Saves the text in History |

### Stored

The text, in `history/`, if history is on. On Linux, `dictation-linux.json` keeps
the slots of the two keys and the typing permission token. No audio.

### Choosing the keys

**Add a shortcut key**, or **Change**, opens a small window that shows the keys as they are pressed. **Add
this** or **Set this**, at its top right, keeps them. Pressing others chooses again.

- Any key can be chosen, alone or with one or two more. Not Escape, Enter or Tab, and not the keys of the other
  shortcut. The window says what is wrong, and what a key can no longer do while dictation is on.
- A key that writes, such as Space or a letter, writes nothing while it is part of the shortcut.
- Alt or the Windows key with another key still works as ever. Alone, the Windows key no longer opens Start.
- `fn` can be chosen on Windows where the keyboard tells of it, as some laptops do (a Lenovo IdeaPad Flex 5:
  code `0xFF`, scan code `E0 63`, down and up like any key). It is saved as `Fn`; the old `fn` is right Ctrl.
  Where it does not show up in the window, the keyboard keeps it to itself.
- The keys are read for this window only while it is open and Loudio is in front. Dictation waits only then.
- Opening it while the dictation key is held cancels that recording.

### The key on GNOME

- A laptop's `fn` that reaches the computer arrives as `XF86WakeUp`; Loudio writes it as `fn`.
- GNOME brings a window forward only if nothing newer was done since the tap, and a touchpad tap
  reaches it about 190 ms late. A held key that repeats is newer, so the dock opened nothing. The
  Bar's extension ends the repeats with a press of a key that means nothing to any app.
- A held key repeats about 30 times a second, and the desktop tells of each as a press. Loudio takes
  one within a second of the last as the same press.
- GNOME gives an app's shortcut to ordinary windows only. The Bar's extension lets the dictation keys
  through in the overview, the window switcher and menus too, not on the lock screen.
- GNOME tells of a key let go only if no other modifier is down then. Let go with Alt still held from
  Alt+Tab, it was never told, and Loudio kept listening. Once the modifier is up, the extension presses
  the key and lets it go again: GNOME drops both if the key is still held, and otherwise tells.
- Without the extension the last two do not work.
- With fn held, many laptops send `XF86SelectiveScreenshot` for Print Screen, and GNOME has nothing for
  it. Settings → General then shows **Print Screen while holding fn** with **Fix**, which adds that key to
  GNOME's `show-screenshot-ui` (`linux/desktop.rs`). Print alone is added only if no key opens the panel,
  and not if it starts a command of the person's own. Not offered in the snap and Flatpak, which cannot
  reach the setting.
- Which of F1 or its picture a key sends is decided by the keyboard (Fn Lock), so no app can change it.

### Platforms

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Status | Works | Works on GNOME 50 (Wayland) | Works: tried with a voice in Notepad on Windows 11. Editing and learning: built, untested | Partly |
| How | Key listener, `cpal`, ⌘V, Accessibility | Desktop portals, `pw-record`, Ctrl+V, D-Bus | Keyboard hook, `cpal`, Ctrl+V, UI Automation | Accessibility service with a floating button |
| Differences | | No other-key cancel: the portal reports only this shortcut. Escape and terminals need the GNOME extension. Needs a desktop with the GlobalShortcuts and RemoteDesktop portals | The key is right Ctrl until another is chosen. It is kept from other apps while held, so a click or Alt+Tab changes windows as usual while you speak. It cannot type into an app run as administrator | Hold a 56 dp button, up to 120 s; a smaller model, no Clearer, Shorter or History |

**Source.** `src-tauri/src/dictation/` (`machine.rs`, `service.rs`, `capture.rs`,
`macos.rs`, `windows.rs`, `typing.rs`, `learn.rs`, `mod.rs`, `linux/`), `components/home/useDictationStatus.ts`,
`src-tauri/android/`.

**Check it.** Run `cargo test --manifest-path src-tauri/Cargo.toml --lib machine`.
Then, in a text editor: hold, speak, release; tap (nothing happens); double press,
speak, press; hold and press Escape; hold and stay silent ("Nothing was heard.");
dictate in the middle of a sentence and check the small letter and the spaces; copy
a word first, dictate, and check the old word is back on the clipboard.

---

## 5. From sound to text: the steps

Dictation, files and notes share these. The order matters: each step expects the
one before.

| # | Step | What it does | Code |
| :-- | :-- | :-- | :-- |
| 1 | Is there a voice? | Dictation and notes only: no voice, no transcription | `speech.rs` |
| 2 | Split at pauses | With Auto Detect only. A pause of about 0.36 s cuts; pieces shorter than 1.5 s join a neighbour | `phrases.rs` |
| 3 | Speech to text | `whisper-cli`, all pieces in one run, with your Dictionary as a hint | `transcription.rs` |
| 4 | Wrong language? | A guess you do not speak, or an unsure one (under 0.5), is heard again in your main language | `transcription.rs` |
| 4b | Too little text? | With a Dictionary: 2 s of speech or more with under 6 letters a second is heard again without the Dictionary, and the longer text is kept | `speech.rs`, `transcription.rs` |
| 5 | Remove what Whisper adds | `[BLANK_AUDIO]`, `(music)`, `*sighs*`, ♪, "Thanks for watching" at the end, the hint itself read back | `vocabulary.rs`, `speech.rs` |
| 6 | Remove loops | Up to three words repeated four or more times become one copy; a sentence of four words or more written twice in a row becomes one | `vocabulary.rs` |
| 7 | Calm capitals | Text that is nearly all capitals goes back to normal | `vocabulary.rs` |
| 8 | Learned fixes | Every fix in use is replaced, longest first, whole words only | `vocabulary.rs` |
| 9 | Light clean-up | Except in Exact: "um", "uh", "er" and doubled words go ("very very", "had had", "no no" stay) | `vocabulary.rs` |
| 10 | Spoken marks, new lines | [Section 15](#15-punctuation-and-layout-by-voice) | `vocabulary.rs` |
| 11 | Finish sentences | Capitals at the start, "I", days and months; a full stop at the end | `vocabulary.rs` |
| 12 | Tone | Clearer or Shorter, in parts if long, checked against your words | `rewrite.rs`, `commands.rs` |
| 13 | Punctuation by the model | Marks and capitals only; used only if every word is the same | `rewrite.rs` |
| 14 | Snippets | Triggers become their saved text, exactly | `vocabulary.rs` |
| 15 | Fit and type | Dictation only, [section 4](#typing-the-result) | `macos.rs`, `linux/` |

**The hint to Whisper** reads "Technical vocabulary: Supabase, Flatpak, …." and is
at most 600 characters. The words fixed most often come first, so they are never
the ones left out. It is repeated for every 30 s of audio.

**The hint can swallow speech.** The small model sometimes writes one entry, "(PoA)", in
place of 17 s of talking, or only the end of what was said; step 5 then drops it as made up.
Step 4b hears such a stretch again. On a real 20-minute call that was 12 of 149 stretches:
10 had lost words and got them back, the other 2 kept their text, for about 13% more time.
Seconds of speech are counted by the voice detector, so a pause is not mistaken for it. A
Chinese, Japanese or Korean character counts as 3 letters. It is written to the log, without
the words.

**If whisper.cpp fails**, the Python engine is tried. If both fail the message is
"Primary transcription failed: … Fallback failed: …".

**Where the time goes** is written to the log after each job: `speechMs`, `toneMs`,
whether it was rewritten, and how many words (never the words).

**Check it.** `cargo test --lib -- vocabulary:: speech:: phrases::` covers the rules (59 tests).

---

## 6. Languages and translation

**Purpose.** Keep each phrase in the language it was spoken in, or turn speech into
another language.

**Where.** Settings → General (languages), Settings → Speech (translation).

![Languages in Settings → General](screenshots/guide/settings-general.png)

**Behaviour**

- **Auto Detect** (the default): each phrase between pauses keeps its own language.
  Pause briefly when you switch; without a pause the switch stays in one phrase.
- **Main language** and **Other languages you speak** limit the guess. The main one
  always stands. Another of yours stands if Whisper is at least 0.5 sure. Anything
  else is transcribed again in the main language.
- **A fixed language** turns everything into that language.
- Languages offered: English, Hindi, Bengali, Spanish, French, German, Japanese.
- **Translate** (Settings → Speech → Task): **Auto (English)** uses Whisper itself.
  Any other target transcribes first, then runs Meta's NLLB-200 in the Python
  engine: Small (2.5 GB, faster) or Large (5.5 GB, more accurate), downloaded on
  first use.
- If translation fails, the transcript is kept as spoken and an error is shown:
  nothing you said is lost.

**Settings.** `language` = `auto`, `spokenLanguages` = `["en"]`,
`task` = `transcribe`, `translateTargetLanguage` = `auto`,
`translationModelSize` = `small`.

**Platforms.** macOS works. Linux: works for dictation; translation is untested.
Windows: transcribing works, also with the Python engine installed; translation is untested. Android: the engine's own translation to
English only.

**Source.** `phrases.rs`, `transcription.rs`, `translation.rs`, `SettingsPage.tsx`.

**Check it.** With English and Hindi chosen, say an English sentence, pause, then a
Hindi one: each should come out in its own script.

---

## 7. Transcribe a file in History

**Purpose.** Turn a voice recording you already have into text.

**Where.** History → **Transcribe a file**. Also **Transcribe Audio File…** in the app
menu (⌘O), and Ctrl+O in the window on Linux.

**Steps.** Press the button, choose a file, wait. The text appears at the top of the
list.

**Behaviour**

- The picker shows `.mp3 .wav .m4a .flac .aac .ogg`. No video: use
  [Import a recording](#9-import-a-recording-into-notes) for that.
- One file at a time. The button reads "Transcribing…", and the line under the title
  shows progress, such as "Downloading the small speech model (one time): 120 of 487
  MB (24%)".
- It goes through all the steps in [section 5](#5-from-sound-to-text-the-steps) except
  the first and the last, so the Dictionary, your tone and snippets apply.
- With **Copy results automatically** on, the text is also copied: "Transcribed
  voicemail.m4a and copied the text."
- Nothing found: "Nothing was recognised in that file."
- There are no speakers and no summary. For those, import it into Notes.

- Every format but `.wav` is converted with ffmpeg first, since `whisper-cli` cannot read `.m4a`, `.aac`
  or Opus. The converted copy is deleted when the transcription ends. Without ffmpeg, only `.wav`,
  `.mp3`, `.flac` and some `.ogg` files work. Checked on 12 December 2026 with whisper-cli 1.9.6 on macOS.

**Settings.** `autoCopy` (on in a new install), language, model, tone.

**Stored.** The text, the file's name and the time, in `history/`. The file itself is
not copied or changed.

**Platforms.** macOS, Linux and Windows: works. Android: not built.

**Source.** `components/home/pages/HistoryPage.tsx`, `useHistory.ts`,
`transcribe_file_to_history` in `commands.rs`, `transcription.rs`.

**Check it.** Transcribe a `.wav`, an `.mp3` and an `.m4a` of the same sentence.

---

## 8. Notes for calls and meetings

**Purpose.** Write down what you and the others on a call say, who said it, and what
was decided.

**Where.** The Notes page, the Bar's notebook button, and **Take notes** in the tray
menu.

![The Notes page](screenshots/guide/app-notes.png)

### Steps

1. Tell the others you are taking notes. Press **Take notes**.
2. Talk. Lines appear a few seconds after each pause.
3. Press **Stop**. Loudio tells the speakers apart, saves the recording, and writes the
   summary.
4. Read, [correct lines](#correcting-the-transcript), rename speakers, copy, or delete.

![A note while it is being taken](screenshots/guide/app-note-live.png)

![The Notes page while a note is taken](screenshots/guide/app-notes-recording.png)

### What happens, in order

| Stage | Shown as | What Loudio does |
| :-- | :-- | :-- |
| 1 | Recording | Records the microphone ("You") and the computer's sound ("Others") as two separate sounds |
| 2 | Recording | Cuts each at pauses and transcribes every piece while recording goes on |
| 3 | Telling speakers apart | Finds the different voices in the others' sound, if speaker labels are downloaded |
| 4 | | Joins both sounds into one recording file |
| 5 | Writing notes | The local model writes a title, summary, decisions and action items |
| 6 | Done | The finished note |

### Cutting and transcribing

- Pieces are at least 4 s long and end at a pause of 0.6 s. A pause is judged against the
  room: up to 1.5 times as loud as the quietest tenth of the last 10 s, so a fan or hum
  does not hide it. Without a pause a piece is cut at its quietest point by 28 s, so one
  long speech never waits.
- A piece needs 0.3 s of sound above silence, then 0.12 s that sounds like a voice.
- Then the **voice detector** (Silero VAD, built into Loudio, 32 ms at a time) keeps
  only the parts where somebody speaks. It starts at a likelihood of 0.35, goes on
  until it stays under 0.2 for about 0.2 s, ignores anything under about 0.2 s, and
  keeps 0.25 s on each side. Speech more than 2 s apart becomes separate lines. This
  stops Whisper writing "Thanks for watching" over typing or breathing.
- Notes are always tidied as Light and never use snippets or translation.
- **Echo:** without headphones the microphone hears the call too. A "You" line of three
  words or more that shares 60% of its words with an "Others" line within 15 s is
  dropped.
- The app can be closed to the menu bar while a note is taken.

### Microphone choice, and when a device changes

- Your voice is recorded from **this computer's own microphone** by default, so
  connecting headphones moves only the call's sound. Settings → General → **Microphone
  for notes** can choose "Same as the system" or any other device.
- If the chosen one is not connected, the system's microphone is used.
- The call's sound follows the system's output: switching to headphones is followed.
- If a sound stops arriving for 3 s (8 s when just opened), it is opened again on the
  current device, waiting twice as long after each try, up to 30 s. Silence still counts
  as arriving: this is only for a stream that died, as macOS leaves it when the output
  moves to Bluetooth.
- A gap of 1 s or more is filled with silence, so later lines keep their true times.

### The finished note

![A finished note](screenshots/guide/app-note.png)

![The rest of it: recording, speakers and transcript](screenshots/guide/app-note-end.png)

- **Title.** Starts as "Notes, 12 Dec, 10:26", then the model's title. Click it to
  change it (1 to 120 characters).
- **Summary, decisions, action items.** 2 to 4 sentences, and up to 8 of each. A long
  meeting is read in parts of 1,200 words first. Every line is checked: each month,
  weekday and number in it must have been said, and at least half of its other words.
  Lines that fail are left out. An action is not repeated as a decision.
- **Recording.** A player, the size, **Save to Downloads**, **Save split** and **Delete
  recording**. One stereo `.m4a` per meeting, about 22 MB an hour: you on the left, the
  call on the right, which telling speakers apart needs. The player and **Save to
  Downloads** have both in both ears; **Save split** copies it as kept, to study each
  side apart (not for an imported recording, which has one track). A copy is named
  after the note, beside any file of that name. The
  recording is kept until you delete it. Deleting it keeps the text; deleting the note
  deletes both.
- **Speakers.** Speaker 1, Speaker 2 and so on, numbered in the order first heard, the
  same number for the whole meeting. Type a name (up to 60 characters) and every line
  changes. When somebody cuts in without a pause, the line is split at the word where
  the voice changes.
- **Copy notes** copies it all as Markdown: "Copied as Markdown."
- **Write the summary again** shows on every finished note with text. The title stays.
- **Select** on the Notes page deletes several at once. The note being taken cannot be
  chosen.

Colours of the names: You `#58a6ff`, Others `#d2a8ff`, then `#7ee787`, `#ffa657`,
`#f778ba`, `#79c0ff` in turn.

### Speaker labels

![The offer to download speaker labels](screenshots/guide/app-notes-import-list.png)

A one-time 55 MB download, offered on the Notes page as **Tell speakers apart** and
listed on the Models page. Without it, lines say "Others". It runs after the note ends,
over the whole recording at once, in about a tenth of its length on an M1 (half the
computer's cores, at most 4), and gives up after 30 minutes. Two stretches are one person
when they sound alike enough (threshold 0.7; higher gives fewer speakers).

**The wrong number of speakers.** A call changes how a voice sounds, so one person can
become several, and two alike can become one. Under the speakers' names, "8 speakers found"
has a number and **Label again**: say how many people spoke, 1 to 12, without yourself
unless it is an imported recording. The engine listens again to the call's side of the
recording and makes exactly that many voices. Lines keep their text and times.

- A name goes to the new speaker who has most of the lines it was on, and to one only.
- If the summary, decisions or action items say "Speaker 2", they are written again; the
  title stays.
- With 1, every line of the call is that person's, at once.
- Not shown without speaker labels, without a recording, or when the Google Meet extension
  already said who spoke.

Right by speaking time, without and with the number: a real call with 4 speakers, 61% and
96%; a mix of 6 test voices, 71% and 97%; 4 similar ones, 52% and 89%; 4 others, 76% and 75%.

### Correcting the transcript

**Purpose.** Put a misheard word right where you read it, by voice or by typing, and teach Loudio
the word at the same time.

![A line being corrected, and what Loudio learned from the last one](screenshots/guide/app-note-correct.png)

**Steps**

1. Double-click a line, or point at it and press its pencil. It becomes a text box.
2. Correct it in any of these ways:

| To | Do this |
| :-- | :-- |
| Add words by voice | Put the cursor there, hold the dictation key, speak, let go |
| Say words again | Select them, hold the key, say them |
| Change words by voice | Select them, hold the key, and say what to do: "fix spelling", "fix Supabase", "make this shorter". Every command in [section 14](#14-editing-selected-text-by-voice) works |
| Type | Type |
| Take the line out | Empty it. **Save** becomes **Remove line** |

3. Press **Enter** or **Save**. **Cancel** leaves the line as it was.

**Example.** "Maybe keerty will join, and the backend runs on super base." Correct both words and save:

| Shown under the line | Why |
| :-- | :-- |
| **super base → Supabase** Learned, and in your Dictionary. | A term: learned at once |
| **keerty → Keerthi** Noted in your Dictionary. Make the same fix once more and Loudio uses it. **Change 2 more in this note** | One plain word for another: needs two fixes |

**Behaviour**

- Only a finished note can be corrected: "This note is still being written. Correct it when it is
  done."
- What is learned follows [the same rules](#what-is-learned-and-what-never-is) as after a dictation, with one
  difference: several fixes in one line are all found, because the whole line is compared at
  once. A change of more than 4 words together, or a line with under half of its words left, teaches nothing.
- The same fix in a second line counts as the second fix.
- Loudio's page tells dictation what is in the box: the text before the cursor, what is selected, and the
  text after (`useOwnField.ts`, `own_field.rs`). The system cannot be asked. macOS tells an app nothing about
  its own focus, and on Linux the page's toolkit does not tell the desktop what is selected. It works for
  every text box in Loudio's window, and ends when another window comes to the front.
- The Bar does not watch for fixes in Loudio's own window. The line is compared when it is saved.
- **Change N more in this note** changes whole words only, in any capitals, and does not count as
  another fix.
- A name said again can be misheard again. Type it once: from then on the Dictionary helps
  the speech model.
- Esc closes the box only if nothing was changed, because Esc also cancels a dictation.
- If the line changed meanwhile, nothing is overwritten: "This line has changed since. Open the note again
  and correct it there."
- The summary is not rewritten by itself. Press **Write the summary again**.
- Labelling the speakers again keeps corrected lines.
- A line holds at most 20,000 characters, and line breaks become spaces.

**Settings.** `learnFromCorrections` = on: off, lines are still corrected and nothing is learned.
`editByVoice` = on, for the spoken commands.

**Stored.** The line, in the note's JSON. What Loudio first wrote stays beside it as `heard`, until you
put it back: with the recording and the times, that is a pair to train a speech model on. Point at the pencil
of a corrected line to read it.

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Typing, learning, change the rest | Works | Works | Built, untested | Not built |
| By voice | Works: saying a word again, adding words at the cursor, and "make this shorter" were tried | Works: the same three were tried, hands-free with a computer voice. The GNOME extension is not needed for it | Built, untested | Not built |

**Source.** `notes/correct.rs`, `learned.rs`, `line_corrections` in `vocabulary.rs`, `dictation/own_field.rs`,
`TranscriptLine.tsx`, `useOwnField.ts`, `LessonsLearned` in `NotesPage.tsx`.

**Check it.** `cargo test --lib -- notes::correct vocabulary::`. Then in a finished note dictate a
word at the cursor, select a word and say another, select a misspelt Dictionary word and say "fix
spelling", and save. Look in the Dictionary.

### Names from Google Meet

A Chrome extension (`browser-extension/`) tells Loudio who is on a Meet call and who is
speaking, so lines have names and the note lists the people.

**Setting it up.** Settings → General → **Names from Google Meet** → **Set up** writes the
extension to a folder and opens it. In Chrome: `chrome://extensions`, Developer mode, Load
unpacked, choose the folder, reload the Meet tab. Its icon shows **ON** while Loudio is
taking notes with names. Loudio brings the folder up to date when a note starts; Chrome uses
the new files the next time it starts.

**What the extension reads.** The name on each `[data-participant-id]` tile, and which tile
is yours (`data-self-name`). Meet's class names are scrambled and change, so they are not
used: a part of a tile without words whose class or style changes twice within 1.2 s is
the voice-level indicator, and that person is speaking until it has been still for 1.2 s.

**Who is you.** Meet no longer always marks your tile. Then you are the one lit while the
microphone, and not the call, carried a voice: at least 1 s, and twice as long as with the
call.

**How it reaches Loudio.** Once a second, or every 3 s while Loudio is not taking notes, it
posts to `127.0.0.1:47823`. Loudio listens there only while a note is being taken, and only
answers the extension: the Origin and Host headers must match, so a web page gets a 403.
A note follows the first call it hears from; a second Meet tab is refused.

**Matching names to voices.** Moments are unreliable, so a whole voice gets a name:

- The name lit for at least 15% of that voice's speech, and for at least half of all
  the names lit during it. Two voices with one name become one person.
- A turn of 1.5 s or more goes to somebody else when only they were lit for 80% of it and
  the voice's own name for less than 20%: two people had been taken for one voice.
- With one other person on the call, every voice is theirs. Nobody is named by guessing:
  a voice no name fits stays "Speaker 2".
- Without the speaker-labels download, the times people were lit are used directly.
- "Asha Rao (Presenting)" is Asha Rao sharing a screen, not another person.

Checked on the sound of a real 20-minute Meet call, with the speaker's border in its video
as the truth: voice grouping alone found 8 speakers; with names the right 4 were found, the
silent person stayed silent, and 97% of the speaking time had the right name.

**In the note.** A **People** list: "5 joined · 4 spoke · 1 stayed silent", then each
person, the longest speaker first, with "Spoke for 1:02" or "Did not speak", and "Joined at
5:30" for anybody first seen after a minute. While recording it shows who is there. If the
page did not show who was speaking, only the names are listed. Renaming a speaker renames
the person. The summary and **Copy notes** use the names.

**When no names come.** 20 s into a note of a browser call, or 90 s after the extension was
last heard from, the Notes page says what to do: set it up, or reload the Meet tab. If it is
set up, the Bar says once "No names from Google Meet. Reload the Meet tab and rejoin."

**Limits.** Names only, as typed when joining; no email addresses. People Meet is not
showing are not seen until Meet's People panel is opened. Two people at one computer are one
name. Chrome and browsers built on it; not the Zoom or Teams apps.

### The offer in calls

![The Bar during a call, in order](screenshots/guide/flow-call.png)

- Every 2 s Loudio checks which apps use the microphone. macOS is asked; on Linux
  `pw-dump --monitor` tells of each change. An open app is not a call; using the
  microphone is.
- Known apps on macOS: Zoom, Microsoft Teams, Webex, FaceTime, Slack, Discord, Skype, and
  calls in Chrome, Safari, Arc, Edge, Brave and Firefox.
- Known apps on Linux, by the name of their program: Zoom, Teams, Webex, Slack, Discord,
  Skype, Signal, Telegram, and calls in Chrome, Chromium, Firefox, Brave, Edge, Opera and
  Vivaldi.
- The Bar shows "Call started in Zoom. Take notes?" with a button and ×. **Nothing is
  recorded without a click.** × means not again in this call.
- Notes started from the offer stop when the app has been off the microphone for 15 s:
  "Zoom call ended. Notes saved." Notes started another way are stopped by you.
- Muting can take an app off the microphone. On Linux the call goes on while the sound that
  came with it still plays, unless the app was already playing something, such as music,
  10 s before. macOS looks at the microphone alone, so 15 s of such a mute ends the notes.
- On Linux the offer leaves after 30 s, because a call's own buttons are often underneath.
  It steps aside for a dictation or a learned card, then comes back.
- macOS: it needs the Bar shown at all times, and macOS 14 or later. Linux: it needs the
  extension, and `pw-dump` (package `pipewire-bin`).

### Messages

| Message | When |
| :-- | :-- |
| "Only your microphone is being recorded. To include the other people on a call, allow System Audio Recording for Loudio in System Settings > Privacy & Security." | macOS, not allowed |
| "Only your microphone is being recorded: this computer's sound, with the other people on a call, could not be captured." | Linux, Windows |
| "Nothing could be recorded." | Neither sound opened |
| "Notes are already being taken." | Started twice |
| "Too little was said to summarise." | Under 20 words |
| "Download the rewrite model in Tone to get a title and summary." | No rewriting model |
| "Loudio closed while taking these notes. What was heard is kept." | Quit or crashed during a note |
| "Speakers could not be told apart: …" | The speaker engine failed; the transcript stays |

**Settings.** `notesMicrophone` = `builtin`, `offerNotesForCalls` = on. Language and
speech model as for dictation.

**Stored.** `notes/<id>.json` (the text) and `notes/<id>.m4a` (the sound). While
recording, two plain sound files are in `runtime/work/`; they are deleted once the
`.m4a` is written. If that fails they stay and are tried again at the next start.

### Platforms

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Status | Works | Built, untested | Works: a note of the computer's sound with two voices, its labels, summary and an import were tried | Not built |
| How it records | Core Audio, with the System Audio Recording permission. Not tested on older versions of macOS | `pw-record` or `parec`: the microphone and the output's monitor | WASAPI through the same library as macOS | |
| Call offer | Yes | Yes, with the GNOME extension | Built, untested: from the list Windows keeps of apps using the microphone | |
| Where Take notes is | Bar, page, tray | Bar (extension), page, tray | Bar, page, tray | |

**Source.** `src-tauri/src/notes/` (`mod.rs`, `segmenter.rs`, `voice.rs`, `speakers.rs`,
`people.rs`, `summarize.rs`, `store.rs`, `meetings.rs`, `linux_calls.rs`, `linux_capture.rs`), `NotesPage.tsx`,
`useNotes.ts`, `useSpeakerLabels.ts`.

**Check it.** Play a spoken video in a browser, press Take notes, talk over it with and
without headphones, connect Bluetooth headphones in the middle, then Stop. Check both
sides are there, the times are right, and the recording plays you left and the video
right.

---

## 9. Import a recording into Notes

**Purpose.** Make a note from a recording made elsewhere: a phone's voice memo, a call
saved by Zoom, a video.

**Where.** Notes → **Import a recording**.

![An imported recording being written up](screenshots/guide/app-note-importing.png)

**Steps.** Press the button, choose a file. The button reads "Reading the file…" while the
sound is converted, then the note opens and fills in.

**Behaviour**

- Audio: `mp3 wav m4a flac aac ogg opus wma aiff aif caf amr`. Video: `mp4 mov m4v mkv
  webm avi 3gp`.
- ffmpeg converts it to 16 kHz mono first, so every format works.
- A quiet recording is brought up, at most 10 times, so a phone left across the table is
  not taken for silence.
- The note is named after the file. Progress reads "Transcribing the recording… 41%. You
  can leave this page; deleting the note stops it."
- Everyone is on one track, so nobody is "You". Lines say "Speaker" until voices are told
  apart, then "Speaker 1" and so on.
- Then the same steps as a live note: speakers, recording, summary. The recording is kept
  as a smaller one-track file (32 kbit/s).
- One import at a time.

| Message | When |
| :-- | :-- |
| "A recording is already being imported. Try again when it is done." | A second import |
| "ffmpeg is needed to read recordings. Install it from Help > System Readiness." | No ffmpeg |
| "Loudio could not find any sound it can read in that file." | Not audio, or damaged |
| "There is no sound in that file." | Under 1 s |
| "Loudio closed before this recording was written up. Import the file again for all of it." | Quit during an import |

**Platforms.** macOS and Windows work. Linux: built, untested. Android: not built.

**Source.** `src-tauri/src/notes/import.rs`, `chooseRecording` in `lib/tauri/commands.ts`.

**Check it.** Import a phone voice memo and an `.mp4`. Delete a note while it imports and
check the work stops.

---

## 10. Spelling: learning, hints and fixes

**Purpose.** A word Loudio hears wrong is fixed once by you, and comes out right from
then on. Loudio also shows where else the same mistake is, and fixes those.

**Where.** In any app, right after a dictation. The card appears above the Bar. In Notes, at any time: see
[Correcting the transcript](#correcting-the-transcript).

![Learning a fix, in order](screenshots/guide/flow-learning.png)

### Steps

1. Dictate: "The data is in super base now."
2. Correct the word in the text by hand: "super base" to "Supabase". Stop typing.
3. Within a second the Bar shows **Learning your fix…**; about 3 s after your last change,
   the card.
4. If the card lists more of the same mistake, press **Fix it** or **Fix all 2**.

### The learned card and its hints

| Part | Shows |
| :-- | :-- |
| Title | **Learned** (green), or **Noted** (grey): seen once, not used yet |
| The fix | ~~super base~~ → **Supabase** |
| Your text | The dictation as it reads now. The fixed word is marked green, what is still wrong is marked amber |
| **Still here:** | Each mistake left, with how many: "superbase, Supabse ×2" |
| Hint | "Select any text and say “fix Supabase”, or “fix spelling” for every learned word." When Noted it starts with "Fix it once more and Loudio will use it." |
| **Fix it** / **Fix all N** | Only when something is left |
| × | Closes the card |

| Learned, with more to fix | Learned, nothing left | Noted |
| :-: | :-: | :-: |
| ![Learned card](screenshots/guide/bar-14-learned-left.png) | ![Learned card, nothing left](screenshots/guide/bar-15-learned.png) | ![Noted card](screenshots/guide/bar-16-noted.png) |

The card stays 15 s, and longer while you point at it. A new dictation takes it away.

### How a fix is noticed

The numbers are the same on both systems. macOS: `dictation/learn.rs`. Linux:
`dictation/linux/learn.rs`. What they share is in `dictation/fixes.rs`.

1. Half a second after typing, the field is read through Accessibility, and the dictation
   is found in it. The text before and after it is remembered.
2. For **90 s** the field is read once a second.
3. If the dictation's words change, the Bar says "Learning your fix…". Typing more after it
   does not count. Nor does deleting most of it: at least half the words must still be there.
4. Once the text has stayed the same for **3 readings**, the old and new words are compared.
5. The fix is saved to the Dictionary at once, even if Loudio's window is closed.
6. Watching goes on, so a second word can be fixed and learned too.

It stops early if the text around the dictation changes, if the field can no longer be
read, or if it is emptied: pressing Enter in a chat sends the message and is not a
correction.

**On Linux** the field is read through the GNOME extension, from what the app tells input methods:

- The dictation is found again by up to 40 characters on each side of it, held in memory for two
  minutes and never saved.
- It has 4 s to show up. Some apps tell nothing until you click or type; the place worked out from
  the field before the paste is used then.
- Going to another window and back is fine: it waits, where macOS stops.
- A second dictation in the same field keeps the first one watched. A fix seen twice counts once.
- Terminals tell nothing: the log says "No corrections to learn here: this app does not show its
  text".

**Fix one word, then wait for the card.** Two fixes made quickly in different places look
like one long change, which is too long to learn.

### What is learned, and what never is

| | Example | Why |
| :-- | :-- | :-- |
| **Learned at once** | super base → Supabase; CACD → CI/CD; note taker → NoteTaker | A term: capitals inside, digits or symbols, or words joined or split |
| **Noted, learned at the second fix** | cloud → Claude; Laudio → Loudio | One plain word for another. Learned at once, it would change every later "cloud" |
| **Never** | send → email | A change of wording: too different in letters (more than half) |
| **Never** | Thursday → Friday; 10 → 15; June → July | Another day, month, time or number: the meaning changed. Add it in the Dictionary yourself if it is wanted |
| **Never** | why are the → via the | Only small grammar words |
| **Never** | app → `./app_arm64.deb`, `src/main.rs`, `notes.pdf` | File names and paths are typed once, not said |
| **Never** | loudio → Loudio | Only the capitals changed. Add the word in the Dictionary instead |
| **Never** | A change longer than 4 words | A rewrite, not a fix |
| **Never** | Anything in a password field | It is not read |
| **Never** | A dictation of one word | Too little to compare |

**A fix needs to be made twice** when both sides are one ordinary word of letters with no
capital after the first. This is `needs_second_fix` in `src-tauri/src/vocabulary.rs`. Fixing
the same word a different way starts the count again. A fix you type yourself in the
Dictionary is used at once.

### The Fix button

Pressing it, within **2 minutes** of the fix:

1. Checks the same field is in front and the text around the dictation is unchanged. On macOS only
   a length and a fingerprint of that text were kept, never the text.
2. macOS: selects the dictation, checks that exactly that is selected, and types it again fixed, so
   one Undo takes it back. Linux: the extension puts the fixed text in its place. It does nothing if
   text is selected, or if a line break lies between the cursor and the dictation.
3. The Bar says "Fixed superbase → Supabase, Supabse → Supabase" for 4 s. Three are named,
   then "and 2 more".

If any check fails nothing is changed, and it says "Select the text and say “fix spelling”."

### Close spellings

Beside exact copies of the mistake, Loudio finds words **spelled close** to the term:

- four letters or more, the same first letter;
- one letter different, or two when both words have 7 letters or more;
- closer to that term than to any other;
- and **not a real English word**, by the system's list at `/usr/share/dict/words`.

Where there is no word list, only exact mistakes are fixed. macOS has one. Ubuntu has one if
the `wamerican` package is installed. Windows has no list; its own spell checker for English is asked
instead.

### Fixing spelling later, by voice

Select text in any app, hold the dictation key and say:

| You say | Loudio fixes |
| :-- | :-- |
| "Fix spelling", "fix the spelling", "correct my spelling mistakes", "check spelling", "spell check", "spellcheck this" | Every learned fix in use, and words close to any Dictionary term |
| "Fix Supabase", "fix the word Supabase", "correct every Supabase" (any word in your Dictionary, up to four words) | Only that word, even if it is only Noted |
| "Fix Meer" (the mistake itself) | The word it was learned from |

"Please…" and "Loudio, …" in front work too. The rewriting model is not used, so it takes no
time. The Bar then says what changed.

- "Fix spelling" with nothing learned to fix hands the text to the rewriting model with "Fix
  the spelling mistakes only".
- "Fix Supabase" with none misspelt: "No misspelt Supabase in the selection".
- It never changes a real English word into a name.

**Settings.** `learnFromCorrections` = on (Settings → Privacy → **Learn from my
corrections**); `editByVoice` = on for the voice commands.

**Stored.** The word pair, in `learnedTerms` in `settings.json`: `heard`, `intended`, `hits`,
`manual`. The log also records the pair when it is saved.

### Platforms

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Learned fixes applied to new text | Works | Works | Built, untested | Built, untested |
| Noticing a fix, the card, the Fix button | Works | Works on GNOME with the extension, in apps that tell the desktop about their text (GTK, Chrome, Electron) | Built, untested, in apps that tell Windows about their text | Not built |
| "Fix spelling" by voice | Works | The same | Built, untested | Not built |
| Close spellings | Works | Needs a word list (`wamerican`) | Built, with the spell checker of Windows; only its tests were run | Not built |

**Source.** `dictation/fixes.rs`, `dictation/learn.rs`, `dictation/linux/learn.rs`, `spelling.rs`,
`vocabulary.rs` (from `correction_candidates` to `learnable`), `LearnedFix` in
`components/bar/BarOverlay.tsx`, `_showLearned` in `gnome-extension/…/bar.js`.

**Check it.** `cargo test --lib -- spelling:: vocabulary:: learn:: fixes::`. Then dictate a made-up
name twice in one sentence, fix one, wait for the card, press Fix it, and press ⌘Z.

---

## 11. Dictionary

**Purpose.** Names and words spelled your way.

**Where.** The Dictionary page.

![The Dictionary, with one fix still learning and one not used](screenshots/guide/app-dictionary.png)

**Steps**

1. Type a **word or phrase** and press **Add**: a hint for the speech model.
2. Or also fill in **Often misheard as**: that text is always replaced.
3. Use the pencil to change an entry, the bin to remove it, and Search to find it.

**Behaviour**

- An entry is saved exactly as typed. A word all in small letters gets a capital only at the
  start of a sentence.
- A fix for "super base" also catches "superbase" and "super-base".
- Text that already reads right is left alone: "AcmeCloud.ai" never becomes
  "AcmeCloud.ai.ai".
- Labels: **Learning** (one more fix and it is used), **Not used** (looks like a change of
  wording; remove it or edit it). No label: in use.
- Changes are saved as you make them.

**Import and Export.** One JSON file, `loudio-dictionary.json`, to keep a copy or carry it to
another computer. Importing adds and updates, and never removes: "Imported: 12 added, 1
updated, 30 already here."

| Message | When |
| :-- | :-- |
| "That file could not be read. Choose one exported from Loudio." | Not JSON |
| "That is not a Loudio dictionary or snippets file." | Other JSON |
| "That file holds snippets. Import it on the Snippets page." | The wrong page |
| "That file was made by a newer Loudio. Update this one to import it." | A later format |

**Stored.** `customVocabulary` (one word a line) and `learnedTerms` in `settings.json`.

**Platforms.** macOS and Linux work. Windows: built, untested. Android: no page.

**Source.** `DictionaryPage.tsx`, `WordFileButtons.tsx`, `lib/word-files.ts`, `vocabulary.rs`.

**Check it.** Add a name, dictate it. Export, remove it, import, and check it is back.

---

## 12. Snippets

**Purpose.** Say a short phrase, get saved text: an address, a signature, a link.

**Where.** The Snippets page.

![Snippets](screenshots/guide/app-snippets.png)

**Steps.** Fill in **When I say** and **Type this**, press **Add**. Then say the phrase while
dictating.

**Behaviour**

- Capitals and punctuation around the words do not matter. Longer triggers are tried first.
- `address`, `id`, `handle`, `number`, `link` or `url` right after the trigger belongs to it:
  "my work email address" uses "my work email".
- The saved text is typed exactly, and never reworded: a dictation that says a trigger is
  punctuated but not rewritten by Clearer or Shorter.
- Said alone, only the saved text is typed, with no full stop. Said at the end, no full stop
  is added after it.
- The same trigger again: the button reads **Replace**.
- Import and Export work as in the Dictionary (`loudio-snippets.json`).
- Notes never use snippets.

**Stored.** `snippets` in `settings.json`: `trigger`, `expansion`.

**Platforms.** macOS and Linux work. Windows: built, untested (files). Android: the rule runs on each
result, untested; there is no page tested there.

**Source.** `SnippetsPage.tsx`, `apply_snippets` in `vocabulary.rs`.

**Check it.** Save "my test line", then say it alone, in the middle of a sentence, and at the
end.

---

## 13. Tones

**Purpose.** Choose how much your words are tidied.

**Where.** The Tone page.

![The Tone page](screenshots/guide/app-tone.png)

| Tone | What it does | Model |
| :-- | :-- | :-- |
| **Exact** (default) | As said, "um" included. Loops and made-up lines still go, and it is punctuated | Punctuation only |
| **Light** | Takes out "um", "uh" and repeated words. Rewords nothing | Punctuation only |
| **Clearer** | Fixes grammar, applies "no wait" corrections, splits long sentences | Rewrites |
| **Shorter** | The same in fewer words | Rewrites |

**Steps.** Click a tone; it is used from the next dictation. To compare, type text or press
**Use my last dictation**, then **Compare**. The results are real, from this computer.

**Behaviour of Clearer and Shorter**

- Only for text of 4 words or more that is at least 80% Latin letters. Others are tidied as
  Light: the small models garbled Hindi.
- The model sees up to 400 characters before the cursor, so the new words follow on.
- It has 10 s. **A long text goes in parts:** above 87 words it is divided into parts of up to 70, each
  with 20 s. After a minute the rest is left as it was said. It is divided at the end of a sentence if
  it can be, else after "okay", before "so", "but", "because" or "then", at a comma, and before "and"
  only as a last resort; never between a slip and its correction ("no, sorry"). A part that fails the
  checks keeps your words. 100 words take about 10 s. On Linux the Bar counts: "Rewriting 2 of 4…",
  "Punctuating 2 of 4…"; on macOS it says "Working…".
- If the model is not loaded yet, Light is typed now and the model starts
  loading for next time: a dictation never waits for it.
- **Every rewrite is checked**, and Light's text is used if it fails:
  - the length must be 35% to 125% of yours for Clearer, 15% to 100% for Shorter (plus 6
    words);
  - at least 60% of its longer words must be yours;
  - every number you said must be in it.
- Long dashes the model adds between words become commas.
- If the text has words like "said", "asked" or "wow", a second pass adds quotation and
  exclamation marks, unless the text was long.

The Tone page compares in one go, without parts, so a long text there can end in "The rewrite model did
not answer."

**Punctuate with the local model** (Settings → Dictation, on) adds marks and capitals in every
tone. Its answer is used only if every word is the same, in the same order.

**Setting it up.** The page shows what is missing: the engine (llama.cpp: a
download of 17 MB on macOS, 37 MB on Linux, 39 MB on Windows, which comes along with the model) and the model (1.1 GB for the default).

| Message on a tone | Means |
| :-- | :-- |
| "Rewritten in 1.4 s" | Used |
| "The model's answer strayed from what was said, so Light's text would be typed instead." | Failed the checks |
| "Too short to rewrite; Light's text would be typed." | Under 4 words |
| "Set up the rewrite model below to see this." | Not installed |

**Settings.** `cleanupLevel` = `exact`, `smartPunctuation` = on, `rewriteModel` =
`qwen2.5-1.5b`.

**Memory.** The model is loaded while a rewriting tone or the punctuation is on: about 1.3 GB
for the default. Unused for 10 minutes, it is freed, and starting a dictation loads it again; that
dictation waits up to 8 seconds for it, and is typed as heard if it takes longer. After only
comparing, it is freed after 5 minutes.

**Platforms.** macOS, Linux and Windows work: on Windows all four tones were compared with Qwen2.5 1.5B.
Android: not built.

**Source.** `TonePage.tsx`, `RewriteEngine.tsx`, `rewrite.rs`, `rewrite/downloaded_engine.rs`,
`finish_response` in `commands.rs`.

**Check it.** `cargo test --lib -- rewrite::`. Then compare the sample on the page.

---

## 14. Editing selected text by voice

**Purpose.** Change text that is already written by saying what to do.

**Where.** Any app. Settings → General → **Edit selected text by voice**.

**Steps.** Select text. Hold the dictation key, say what to do, let go. The Bar shows
"Editing…", then "Edited", and the selection is replaced.

| You say | Result |
| :-- | :-- |
| "Make this shorter", "shorten it", "summarize this" | Shorter, same meaning |
| "Make it more formal", "make this friendlier", "make it casual" | Another tone of voice |
| "Fix the grammar", "proofread this" | Mistakes corrected |
| "Fix spelling", "fix Supabase" | [Learned words](#fixing-spelling-later-by-voice), without the model |
| "Rephrase this", "simplify it", "expand this" | Reworded, plainer, longer |
| "Turn this into bullets", "format this as an email" | Laid out differently |
| "Translate this to Hindi" | Translated |
| "Loudio, add a greeting" | Anything else |

![The commands, on the Help page](screenshots/guide/app-help-commands.png)

**What counts as an instruction.** Dictating over a selection normally replaces it, so only
clear ones count:

- anything starting "Loudio, …" or "Hey Loudio, …";
- one command word alone ("Summarize.");
- a command word (make, rewrite, rephrase, reword, fix, correct, shorten, summarize,
  translate, expand, simplify, turn, convert, change, format, polish, improve, proofread,
  capitalize, tidy, clean) with a word that points at the text ("this", "it", "the grammar",
  "email"…) within the next four;
- "translate … to …".

"Please" and "can you" in front are fine. More than 30 words is dictation. "Fix the bug in
login" is dictation too.

**Limits.** 5,000 characters: "That is too much text to edit at once. Select less." The model
has 90 s. Without it: "Download the rewrite model in Tone to edit text by voice."

**How the selection is read.** macOS: through Accessibility; where an app does not show it, ⌘C is
pressed and the clipboard put back. Linux: through the GNOME extension. In Loudio's own window, on both: from
[its page](#correcting-the-transcript). Never in a password field.

**Settings.** `editByVoice` = on.

**Platforms.** macOS works. Linux works on GNOME with the extension, not in terminals. Windows:
built, untested. Android: not built.

**Source.** `edit_selection` in `dictation/fixes.rs`, used by `dictation/service.rs` and
`dictation/linux/mod.rs`; `edit_instruction` in
`vocabulary.rs`, `edit` in `rewrite.rs`.

**Check it.** Select two long sentences and say each line of the table. Undo after each.

---

## 15. Punctuation and layout by voice

| You say | You get | Rule |
| :-- | :-- | :-- |
| "comma", "semicolon" | `,` `;` | Joined to the word before |
| "full stop" | `.` | The next word gets a capital |
| "question mark", "exclamation mark" or "exclamation point" | `?` `!` | The next word gets a capital |
| "period", "colon" | `.` `:` | Only at the end, or before a new sentence, and not after "the", "a", "this", "that", "my" or "your": "the trial period" stays words |
| "open quote" … "close quote" (also begin, start, end quote, unquote) | `"…"` | The first word inside gets a capital |
| "open bracket" … "close bracket" (also parenthesis, paren) | `(…)` | |
| "new line" | A line break | Only on its own, after a pause: "a new line of products" stays words. The model is given one line at a time, because it joins lines |
| "new paragraph" | An empty line | The same |

Marks Whisper already put round the spoken word are replaced, so there are never two. These
work in every tone, in files and in notes. English words only.

**Platforms.** macOS and Linux work. Windows and Android: built, untested.

**Source.** `SPOKEN_MARKS`, `apply_spoken_punctuation` and `apply_voice_commands` in
`vocabulary.rs`.

**Check it.** Say "hello comma how are you question mark".

---

## 16. The Bar

**Purpose.** Shows what dictation is doing, and offers it with a click, without ever taking
the keyboard from the app you are typing in.

**Where.** Bottom centre of the main screen, above the Dock. Settings → Dictation → **Show the
Bar at all times**.

### Every state

| State | Picture | Shown when | Stays | You can |
| :-- | :-: | :-- | :-- | :-- |
| **At rest** | ![bar 01 rest](screenshots/guide/bar-01-rest.png) | Nothing is happening and "at all times" is on | Until something happens | Point at it |
| **Open** | ![bar 02 open](screenshots/guide/bar-02-open.png) | The pointer is on the dash | While pointed at | Dictate, take notes, paste the last dictation |
| **Button pointed at** | ![bar 02 open pointing](screenshots/guide/bar-02-open-pointing.png) | The pointer is on a button | While pointed at | Click |
| **Listening, quiet** | ![bar 05 listening quiet](screenshots/guide/bar-05-listening-quiet.png) | The key is held | Until you let go | Escape cancels |
| **Listening, speaking** | ![bar 06 listening loud](screenshots/guide/bar-06-listening-loud.png) | Your voice moves the nine bars | The same | The same |
| **Hands-free** | ![bar 07 hands free](screenshots/guide/bar-07-hands-free.png) | Double press, or the Bar's microphone | Until you press or click | Click the pill to finish |
| **Working** | ![bar 08 working](screenshots/guide/bar-08-working.png) | Transcribing | Until done, at most 3 min | Wait |
| **Editing** | ![bar 09 editing](screenshots/guide/bar-09-editing.png) | An instruction over a selection | Until done, at most 90 s | Wait |
| **Typed** | ![bar 10 typed](screenshots/guide/bar-10-typed.png) | The text was pasted | 1.4 s | |
| **Edited / Fixed** | ![bar 11 edited](screenshots/guide/bar-11-edited.png) | The selection was changed | 1.4 s (Linux 4 s) | |
| **Error** | ![bar 12 error](screenshots/guide/bar-12-error.png) | [Why nothing was typed](#when-nothing-is-typed) | 3.5 s (5 s from Fix) | |
| **Learning** | ![bar 13 learning](screenshots/guide/bar-13-learning.png) | You are changing a word of the dictation | Until it settles, about 3 s | Keep typing |
| **Learned card** | ![bar 14 learned left](screenshots/guide/bar-14-learned-left.png) | A fix was learned or noted | 15 s, longer while pointed at | Fix it, close it |
| **Fixed** | ![bar 17 fixed](screenshots/guide/bar-17-fixed.png) | After Fix it | 4 s | |
| **Tip** | ![bar 19 tip](screenshots/guide/bar-19-tip.png) | 0.3 s after "Typed" goes | 8 s | Close it |
| **Call offer** | ![bar 18 call offer](screenshots/guide/bar-18-call-offer.png) | A call app uses the microphone | Until answered or the call ends; 30 s on Linux | Take notes, or × |
| **Taking notes** | ![bar 04 notes dot](screenshots/guide/bar-04-notes-dot.png) | Notes are recording; the dash is a red pulsing dot | While recording | Point at it |
| **Open, taking notes** | ![bar 03 open notes](screenshots/guide/bar-03-open-notes.png) | Pointed at while recording | While pointed at | Press Stop |
| **Call ended** | ![bar 20 call ended](screenshots/guide/bar-20-call-ended.png) | 15 s after the call app left the microphone | 4 s | |

If more than one card could show, the learned card comes first, then the call offer, then the
tip. A newer state is never hidden by an older one's timer: each change has a number, and a
timer only acts on its own.

With **Show the Bar at all times** off, the Bar appears only while dictating, and there are no
tips or call offers. A learned card still shows, and on Linux the call offer too.

### The buttons

| Button | Does |
| :-- | :-- |
| Microphone | Starts hands-free dictation into the app you were in |
| Notebook, or a red square | Takes notes, or stops |
| Clipboard | Pastes the last dictation again |

### How it behaves

- It never becomes the active app. On macOS its window is turned into a panel that does not
  take focus; before acting, the app that was in front is brought back (up to 0.5 s).
- The mouse passes through it. Loudio checks the pointer every 80 ms: over the dash (an area
  140 × 34 points) it opens. Once open, only the part that shows, plus 6 points, takes the
  mouse.
- A tip or card does not move when pointed at. After closing one, the buttons stay away until
  the pointer leaves.
- It shows on every desktop (Space), on the screen with the menu bar, and is placed again each
  time it appears, so a moved Dock or a new screen is followed.
- If the Bar's page loads late, it asks what to show, so it is never blank.

### Tips

One after each dictation, in turn: new line and new paragraph; hands-free; Escape; fixing a
misheard word; Clearer; the Dictionary; snippets; pausing between languages; the Bar's
microphone. The order starts over when Loudio does. Settings → General → **Show tips after
dictating**.

### On GNOME

GNOME lets no app keep a window above the others, so a small shell extension draws the Bar.

1. Settings → Dictation → **Bar on GNOME** → **Install**. Four files are copied to
   `~/.local/share/gnome-shell/extensions/loudio-bar@sudsarkar13.github.io/` and it is
   switched on.
2. Log out and back in once.
3. After a Loudio update the button reads **Update** if the extension is older.

Loudio and the extension talk over the session D-Bus:

| Direction | Name | Carries |
| :-- | :-- | :-- |
| Loudio → extension | Signal `Changed` | state, locked, message, key, notes, enabled, always |
| Loudio → extension | Signal `Level` | Loudness, 0 to 1 |
| Loudio → extension | Signal `Learned` | heard, intended, noted, the text, what is left. Sent to the extension alone |
| Loudio → extension | Signal `Tip` | The text |
| Loudio → extension | Signal `Offer` | The offer to take notes, or nothing to take it away |
| Extension → Loudio | `GetState`, `ToggleDictation`, `ToggleNotes`, `PasteLast`, `FixLearned`, `TakeNotes`, `Cancel`, `KeyUp` (a key of several, such as Ctrl+Alt+D, let go one by one; from version 10), `Attach`, `Detach` | |
| Loudio → extension | `Field` | Whether it is known, all the field's text, where the selection starts and ends |
| Loudio → extension | `InPassword` | Whether the focused field is a password or a PIN (from extension version 5) |
| Loudio → extension | `TypePassword` | The text. Typed without the clipboard, only into a password field or a terminal (from extension version 6) |
| Loudio → extension | `Terminal` | The process of the terminal in use, or 0 (from extension version 7) |
| Loudio → extension | `SelectForTerminal` | The text. Made the selection, only if a terminal is in use (from extension version 7) |
| Loudio → extension | `Typed` | Nothing. Loudio has just typed (from extension version 8) |
| Loudio → extension | `Untouched` | Whether no key or mouse button was pressed since, in the same window. The shell says only that something was done, not which key (from extension version 8) |
| Loudio → extension | `TypedHere` | Whether the window in use is the one Loudio last typed into (from extension version 9) |
| Loudio → extension | `Replace` | Where, the old text, the new text. Done only if the old text is still there |

Only Loudio gets an answer to the last nine, and never the text of a password or PIN. Each is waited for up to
0.4 s.

| | macOS | GNOME |
| :-- | :-- | :-- |
| States | All above | All above |
| Learned card | Shows the whole dictation, scrolling | Shows about 220 characters around the fix |
| Long rewrites | "Working…" | "Rewriting 2 of 4…" |
| Closes | At the next pointer check | 150 ms after the pointer leaves |
| A dock at the bottom | Sits above it | Moves up while the dock shows |
| Without it | | Desktop notices: "Listening. Let go of the key to finish.", "Transcribing…", errors. The tray icon fills in while listening |

Made for GNOME 48, 49 and 50. KDE and other desktops get the notices only.

**Settings.** `showBarAlways` = on, `showTips` = on.

**Platforms.** macOS works. Linux works on GNOME. Windows works: a window above the others that takes no
focus and is not in Alt+Tab. Android: not built.

**Source.** All: `dictation/tips.rs`. macOS and Windows: `dictation/bar.rs`, `dictation/bar/`, `components/bar/BarOverlay.tsx`, the
`.bar-…` rules in `app/globals.css`. GNOME: `dictation/linux/bar.rs`,
`dictation/linux/extension.rs`, `gnome-extension/loudio-bar@sudsarkar13.github.io/`.

**Check it.** `cargo test --lib -- bar::`. Type in an editor and keep typing while you click each
button: the keyboard must stay in the editor. How it looks and moves:
[section 27](#27-design-and-animation).

---

## 17. The menu bar icon and its menu

**Purpose.** Loudio stays running with its window closed. This is how to reach it.

**Where.** macOS: the menu bar, top right. Linux: the top bar (on GNOME through the AppIndicator
extension, which Ubuntu has). Windows: the system tray.

| macOS | macOS, taking notes | Linux | Linux, listening or notes | Windows | Windows, taking notes |
| :-: | :-: | :-: | :-: | :-: | :-: |
| ![tray macos](../src-tauri/icons/tray/tray-macos.png) | ![tray recording macos](../src-tauri/icons/tray/tray-recording-macos.png) | ![tray linux](../src-tauri/icons/tray/tray-linux.png) | ![tray recording linux](../src-tauri/icons/tray/tray-recording-linux.png) | ![tray windows](../src-tauri/icons/tray/tray-windows.png) | ![tray recording windows](../src-tauri/icons/tray/tray-recording-windows.png) |

The macOS icon is black and macOS tints it to suit the menu bar. The Linux one is white. The
Windows one is in colour. The speech bubble fills in while notes are taken. Pointing at it says
"Loudio", "Loudio: taking notes", or on Linux "Loudio: listening".

### Every item

A left or right click opens the menu. The order is the same on every system.

| # | Item | What it does | If it cannot |
| :-- | :-- | :-- | :-- |
| 1 | **Open Loudio** | Shows the window and brings it to the front, also from the Dock or another desktop | |
| | *line* | | |
| 2 | **Take notes** / **Stop taking notes** | Starts or stops notes, without opening the window. The words change with the state | Opens the Notes page |
| 3 | **Paste last dictation** | Types the last dictation again where the cursor is. Kept in memory until Loudio quits; a voice edit counts too | Nothing happens if there is none yet |
| 4 | **History** | Opens the window on History | |
| | *line* | | |
| 5 | **Settings…** | Opens the window with Settings over the current page | |
| 6 | **Quit Loudio** | Quits. Downloads stop and can resume; the rewriting model is stopped | |

**Differences**

| | macOS | Linux | Windows |
| :-- | :-- | :-- | :-- |
| Status | Works | Works | Shows; its items are not tried |
| Open Loudio | Makes Loudio the active app | On Wayland the window is hidden and shown again, because an app may not bring its own window forward | |
| Paste last dictation | Works | Works | Built, untested |
| Extra | | The menu is set a second time after 2 s, because GNOME can read it before its words are there | |

### Closing, the Dock, and login

| Setting | Key = default | Behaviour |
| :-- | :-- | :-- |
| Keep running when the window is closed | `keepRunning` = on | Closing only hides the window. Off: closing ends Loudio |
| Show Loudio in the Dock (macOS) | `showInDock` = on | Off: only the menu bar icon is left |
| Open at login | Kept by the system | macOS: Login Items; starts hidden. Linux: `~/.config/autostart/loudio.desktop`; starts hidden. Windows: the `Run` list of your account; starts hidden |

- macOS says when it opened an app at login; then no window shows. Opened any other way, the
  window shows.
- On Linux the autostart entry sets `LOUDIO_AT_LOGIN`, and then no window shows. Loudio takes it out of its
  environment as it starts, so it is not there when Loudio starts itself again after an update and the window
  shows. An entry made by an older Loudio gets it at the next start, so the window still shows once.
- The snap cannot set it: "For the Snap version, add Loudio in Startup Applications."
- On Windows it starts hidden only when Windows itself opened it at login. Not tried with a real login.
- On Linux and Windows, starting Loudio again shows the copy already running.

**Source.** `src-tauri/src/tray.rs`, `scripts/tray-icons.py`, `OpenAtLoginSwitch` in
`SettingsPage.tsx`.

**Check it.** Close the window, dictate, use each item, take notes and watch the icon and the
words change.

---

## 18. The app menu and shortcuts

macOS puts it at the top of the screen. Linux and Windows have a button with three
lines at the top left of the window, beside the sidebar's: the menus open beside it, and what a Mac has
in the Loudio menu is below them. All systems read one list, `APP_MENUS` in `lib/app-menu.ts`.

| Menu | Item | Shortcut |
| :-- | :-- | :-- |
| Loudio (Linux and Windows: at the foot of the list) | About Loudio, Check for Updates…, Services, Hide, Hide Others, Show All, Quit | ⌘H, ⌘Q |
| | Settings… | ⌘, |
| File | New Chat | ⌘N |
| | New Task | ⇧⌘N |
| | Open Project Folder… | ⇧⌘O |
| | Transcribe Audio File… | ⌘O |
| | Import a Recording into Notes…, Close Window | ⌘W |
| Edit | Undo, Redo, Cut, Copy, Paste, Select All | The usual |
| View | Voice, Chat, Code | ⌘1, ⌘2, ⌘3 |
| | Show or Hide Sidebar | ⌘B |
| | Browser, Files, Changes: the panels in Code | ⇧⌘B, ⇧⌘F, ⇧⌘D |
| | Copy Results Automatically ✓, Full Screen | |
| Go | Back, Forward | ⌘[, ⌘] |
| | Home | ⇧⌘H |
| | History, Notes, Documents, Dictionary, Snippets, Tone, Training, Models | |
| Developer | Reload the Window | ⌘R |
| | Open Diagnostic Logs…, Check the Speech Engine Again | |
| Window | Minimize, Zoom | ⌘M |
| Help | Loudio Help, System Readiness…, Loudio on GitHub | |

On Windows and Linux Ctrl takes the place of ⌘. Ctrl+Q quits there. Settings closes with Escape, its ×
or a click outside.

On Linux and Windows the arrow keys move through the menus, → and ← open and leave one, and Escape closes them. The cursor
and the selected text stay where they were, and Edit acts there (`edit_text`, through WebKitGTK's own editing
commands). Back and Forward are grey when there is nowhere to go, and the panels outside Code. Browser, Files and
Changes do nothing on a project's own page.

A menu sends a command (`windowCommands.ts`) and the part of the window that knows it acts: `TranscriptionStudio`
for pages, `AppShell` for the sidebar, `ChatView` for the panels. The menu is built once. Only the tick changes later:
building it again made it flash.

**Platforms.** macOS: built, not tried since it was rearranged. Windows: the button, a submenu, Escape and
some shortcuts were tried on 15 December 2026. Linux: every menu
was opened, and Edit tried, in a copy of the window with sample data on 14 December 2026. Not yet tried in the
installed app, like the shortcuts.

**Source.** `lib/app-menu.ts`, `lib/desktop-menu.ts`, `components/home/AppMenu.tsx`, `useDesktopMenuBindings.ts`, `components/home/windowCommands.ts`.

---

## 19. Home and History

**Purpose.** Find what you dictated and copy it again.

**Where.** Home shows the last 6; **See all** opens History.

![Home](screenshots/guide/app-home.png)

![History, choosing entries to delete](screenshots/guide/app-history-select.png)

**Behaviour**

- Text only, newest first. A microphone or a file icon says where it came from, with the time and
  the file's name. Long text shows three lines.
- The copy and delete buttons show when a row is pointed at.
- **Select** chooses several; **Select all**; **Delete selected (2)** asks once more: "Delete 2
  entries" or "Keep". **Clear all** also asks once.
- The list updates by itself when you dictate in another app.
- The newest 2,000 are kept; older ones go by themselves.
- History off: "New dictations are not being kept." with a link to the setting. Files are still
  saved.
- **Recordings from earlier versions** shows only if the old Studio left recordings. They can be
  played, transcribed or deleted, and are never deleted by Loudio itself.
- Home's card says how to dictate, offers **Set up dictation**, or says it is not available here.

**Settings.** `keepHistory` = on.

**Stored.** One file per entry, `history/<id>.json`.

**Platforms.** macOS, Linux and Windows work. Android: not tested.

**Source.** `HomePage.tsx`, `HistoryPage.tsx`, `Selection.tsx`, `OlderRecordings.tsx`,
`useHistory.ts`, `history.rs`, `recordings.rs`.

**Check it.** `cargo test --lib -- history::`. Dictate, see it on Home, copy it, delete it.

---

## 20. Models

**Purpose.** See, choose, download and delete the models, and know what fits this computer.

**Where.** Settings, under Models: a tab each for Speech to text, Rewriting, Read aloud, Scores and Other models. The picture below is of the page Models was before it moved into Settings.

![The Models page](screenshots/guide/app-models.png)

**One of each kind is used at a time:** one speech model and one rewriting model.

| Speech (Whisper) | Download | For |
| :-- | --: | :-- |
| tiny | 78 MB | The fastest; more mistakes |
| base, base.en | 148 MB | Small and quick |
| **small** (default), small.en | 488 MB | A good balance |
| large-v3-turbo-q5_0 | 574 MB | Near the largest's accuracy, compressed |
| medium, medium.en | 1.5 GB | Better with accents and names |
| large-v3-turbo | 1.6 GB | Large-v3's accuracy, much faster |
| large-v3 | 3.1 GB | The most accurate, the slowest |

| Rewriting | Download | Reads pictures | Tests passed |
| :-- | --: | :-: | --: |
| **Qwen2.5 1.5B** (default) | 1.1 GB | | 23 of 35 |
| Qwen2.5 3B (no commercial use) | 2.1 GB | | 30 of 35 |
| Llama 3.2 3B | 2.0 GB | | 28 of 35 |
| Phi-3.5 mini | 2.4 GB | | Not tested |
| VisionPsy2 850M | 577 MB | Yes | 25 of 45 |
| Qwen3-VL 2B | 1.6 GB | Yes | 36 of 45 |
| Gemma 4 E2B | 3.4 GB | Yes | 43 of 45 |
| Qwen3-VL 4B | 3.0 GB | Yes | Not tested |

Nothing in Loudio uses pictures yet.

**Suggested** by memory. Speech: base under 6 GB, small up to 16 GB, large-v3-turbo-q5_0 from 16 GB.
Rewriting: Qwen2.5 1.5B under 12 GB, Gemma 4 E2B from 12 GB.

**Fits this computer.** A model takes about its size, a fifth more, and 0.3 GB of memory. Up to a
quarter of this computer's memory: "Runs well here". Up to two fifths: "May be slow here". More:
"Too big for this computer". "Not enough disk space" when the download and 0.5 GB do not fit.

![A model's details](screenshots/guide/app-model-details.png)

**Steps.** Click a row for its details. **Download**, then **Use this**. **Download again** replaces a
damaged file. **Delete** asks once more; the speech model in use says "Delete (downloads again when
you dictate)".

**Downloads**

- Free disk space is checked first, keeping 2 GB spare.
- The file arrives as `.part` and is renamed only when its size matches exactly.
- A lost connection is tried again after 1, 2, 4, 8, then 16 s, from where it stopped: "Connection
  lost. Resuming in 4 s…". It gives up after 8 tries in a row that bring nothing. No data for 20 s
  counts as lost.
- Linux and Windows: 8 connections at once, in pieces of 8 MB, with **Pause**, **Resume download** and
  **Cancel**. macOS: one connection, no Pause.
- Quitting keeps what arrived.

![The scoreboard](screenshots/guide/app-scoreboard.png)

**The scoreboard** shows the same tests for every rewriting model: rewriting (16), code (6),
automations (5), reasoning (5), memory (3), pictures (10). Run once, on one laptop: a difference of
one or two says little. How to repeat them: [RESEARCH_LOG.md](RESEARCH_LOG.md).

**Use this** saves the choice in Rust, then tells the open window (`models://chosen`). The window saves all
the settings it holds at every change, so without that message it would put the old model back.

**Settings.** `customModel` = empty (the runtime's own, `small`), `rewriteModel` = `qwen2.5-1.5b`.

**Stored.** `runtime/models/ggml-<name>.bin`, `runtime/models/rewrite/*.gguf`, `runtime/speakers/`.
NLLB is in `~/.cache/huggingface/hub`.

**Platforms.** macOS, Linux and Windows work. Android: downloads `base` by itself; no page tested.

**Source.** `ModelsHelp.tsx`, `ModelScoreboard.tsx`, `useDownloads.ts`, `model_info.rs`, `rewrite.rs`,
`download.rs`, `download/`, `disk.rs`.

**Check it.** `cargo test --lib -- model_info:: download:: disk::`. Download a small model, cut the
network halfway, bring it back.

---

## 21. Training examples

**Purpose.** Keep what you said beside how it should be written, to train a model on your own style.

**Where.** **Training** in the sidebar. Switch it on in Settings → Privacy → **Keep examples for
training**; **Review** there opens the same page.

![Training examples](screenshots/guide/app-examples.png)

**Steps.** Switch it on, dictate as usual, open Training. Fix a text with the pencil, approve it with the
tick, delete any with details you would not share, then **Export approved**.

**Behaviour**

- Off until you switch it on. Switching it off keeps what is there.
- Kept for each dictation of 4 to 400 words: what was heard, what Loudio wrote, the tone, the model.
- **Never kept:** audio, notes, files, dictations that said a snippet, the app's name, or the text
  around the cursor.
- At most 5,000. The oldest that are not approved go first; approved ones stay.
- The export is `loudio-examples.jsonl`, one example a line: `said`, `written`, `tone`, `model`,
  `edited`. "Exported. Look through the file before you send it anywhere."
- What to do with it: [TRAINING_GUIDE.md](TRAINING_GUIDE.md).

**Settings.** `keepExamples` = off.

**Stored.** `examples.json`. Exports are in `.gitignore`.

**Platforms.** macOS and Linux work. Windows: built, untested. Android: nothing to keep, since there is
no dictation through this code.

**Source.** `examples.rs`, `ExamplesPage.tsx`, `useExamples.ts`, `lib/examples.ts`.

**Check it.** `cargo test --lib -- examples::`. Dictate five words, review, approve, export.

---

## 22. Settings: every setting

Settings opens over the page with ⌘, or Ctrl+, and from the sidebar, the app menu and the tray. A
change is saved at once and works at once.

| General | Dictation |
| :-: | :-: |
| ![settings general](screenshots/guide/settings-general.png) | ![settings dictation](screenshots/guide/settings-dictation.png) |
| **Speech** | **System** |
| ![settings speech](screenshots/guide/settings-speech.png) | ![settings system](screenshots/guide/settings-system.png) |
| **Privacy** | **About** |
| ![settings privacy](screenshots/guide/settings-privacy.png) | ![settings about](screenshots/guide/settings-about.png) |

| Page | Setting | Key | Default | Shown on |
| :-- | :-- | :-- | :-- | :-- |
| General | Microphone for notes | `notesMicrophone` | `builtin` | All |
| General | Names from Google Meet: a button, not a setting | | | All |
| General | Language | `language` | `auto` | All |
| General | Main language, Other languages you speak | `spokenLanguages` | `["en"]` | All, with Auto Detect. With one language only, nothing is guessed: that one is used |
| General | Copy results automatically | `autoCopy` | on | All |
| General | Offer to take notes in calls | `offerNotesForCalls` | on | All desktops |
| General | Edit selected text by voice | `editByVoice` | on | All desktops |
| General | Show tips after dictating | `showTips` | on | All desktops; needs the Bar at all times |
| General | Key to hold: a button that opens a small window | `dictationKey` | `fn` | All desktops. On Windows `fn` stands for right Ctrl. On Linux the desktop keeps it, and `Insert` is suggested |
| General | Second key: the same | `dictationKey2` | `none` | All desktops. On Linux the desktop keeps it |
| Dictation | Dictate in any app | `dictationEnabled` | off | All desktops |
| Dictation | Show the Bar at all times | `showBarAlways` | on | All desktops |
| Dictation | Bar on GNOME | The extension's own state | | Linux |
| Dictation | Punctuate with the local model | `smartPunctuation` | on | All desktops |
| Speech | Runtime | `profileId` | `recommended-local` | All |
| Speech | Model | `customModel` | empty: `small` | All |
| Speech | Task | `task` | `transcribe` | All |
| Speech | Translate into | `translateTargetLanguage` | `auto` (English) | All, when translating |
| Speech | Translation model | `translationModelSize` | `small` | All, for other targets |
| Speech | Search width | `beamSize` | 5 (1 to 10) | All |
| Speech | Engine path | `manualEnginePath` | empty | All |
| System | Open at login | Kept by the system | off | All |
| System | Keep running when the window is closed | `keepRunning` | on | All |
| System | Show Loudio in the Dock | `showInDock` | on | macOS |
| System | Automatic updates | The window's own storage | on | All; greyed out for snap and Flatpak |
| Privacy | Learn from my corrections | `learnFromCorrections` | on | All desktops |
| Privacy | Keep dictation history | `keepHistory` | on | All desktops |
| Privacy | Keep examples for training | `keepExamples` | off | macOS, Linux |
| Tone page | Tone | `cleanupLevel` | `exact` | All |
| Models page | Rewriting model | `rewriteModel` | `qwen2.5-1.5b` | All |
| Pages | Dictionary, Snippets | `customVocabulary`, `learnedTerms`, `snippets` | empty | All |
| Not shown | Randomness of the speech model | `temperature` | 0 | |
| Not shown | From the old Studio | `micDeviceId` | empty | |

**On Linux** the names are the same. A key is chosen in the desktop's own window, so there is a **Change**
button in place of the list (these pictures are from before that):

| Dictation on Linux | The shortcut on Linux |
| :-: | :-: |
| ![linux settings dictation](screenshots/guide/linux-settings-dictation.png) | ![linux settings shortcut](screenshots/guide/linux-settings-shortcut.png) |

Settings → Speech → Model lists `small`, `medium` and `large-v3`, and the one in use if it was chosen on the
Models page. A saved `large`, which can no longer be downloaded, becomes `large-v3` when Loudio opens.

**Adding a setting** means changing three places together, each with the same default: `AppSettings` in
`src-tauri/src/models.rs` (with `#[serde(default)]`, or old settings files stop loading),
`AppSettings` in `lib/types.ts`, and `DEFAULT_SETTINGS` in `lib/defaults.ts`.

**Source.** `SettingsPage.tsx`, `SettingsDialog.tsx`, `useRuntimeBootstrap.ts`, `models.rs`, `commands.rs`.

---

## 23. System Readiness

**Purpose.** Check that the tools Loudio needs are there, and install what is missing.

**Where.** It opens by itself when something needed is missing. Also the red **Action needed** in the
sidebar, Settings → System → System readiness, and the Help menu.

![The speech model is missing: one button gets it](screenshots/guide/app-readiness-missing.png)

![Everything is there](screenshots/guide/app-readiness.png)

| Tool | Needed | Version | macOS | Linux | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| FFmpeg | Required | 4.0 or later | Inside Loudio | Inside Loudio | Loudio's own download |
| whisper.cpp | Required | 1.5.0 or later | Inside Loudio | Inside Loudio | Loudio's own download |
| Speech model | Required | Whole | Downloaded by **Set up Loudio** | Downloaded by **Set up Loudio** | Downloaded by **Set up Loudio** |
| OpenAI Whisper | Optional | Latest | Private environment | Private environment | Private environment |

On macOS and Linux, tools the person installed themself, with Homebrew, apt or snap, are used first. Loudio's own are
for a computer without them.

**Behaviour**

- The ring counts the **required** tools only. Green, all there; amber, something to install; red, an
  install failed.
- Each card shows the state, the version in words ("Version 9.1 · needs 4.0 or later"), where it is,
  **Install** or **Update**, **Skip**, and the **Manual command** to copy.
- OpenAI Whisper shows one percentage for all of its parts. The sizes beside it are pip's own; what they come to is
  known only roughly beforehand. Unpacking counts the packages that are there.
- A percentage shows only when it was really measured. Otherwise a moving band and the tool's latest
  line.
- Updates are offered only from stable channels, and installed only when you press the button.
- **Continue anyway** is always possible. "1 system update is available." is a banner that can be closed
  for the session.
- In the snap and Flatpak the tools are inside the package: no buttons, "Bundled with this build of
  Loudio".
- llama.cpp and the speaker engine are not listed here: Tone, Models and Notes offer them.
- The page also checks for a new Loudio ([section 24](#24-updates-and-installing)).

**Stored.** `readiness/snapshot.json` (the last good state) and `readiness/skipped.json`.

**Platforms.** One button gets everything on macOS, Ubuntu and Windows, see below. **Update** is offered only for a tool that came
from Homebrew, apt or snap; on Linux an install or update needs rights, and where `sudo` would ask for a password the
command is shown instead. New versions of Loudio's own tools come with Loudio. Android: skipped, the engine is inside the app.

**On a Mac, an Ubuntu or a Windows computer with nothing installed.** Two steps set up everything:

1. Install Loudio and open it. On Windows the setup file opens it by itself.
2. Press **Set up Loudio**. Loudio downloads what it needs, turns dictation on, and opens Home by itself when that is
   done. With the suggested speech model that is 488 MB on macOS and Ubuntu, and about 530 MB on Windows.

The desktop then asks whether Loudio may hear you and type. Home says **One thing left** until that is allowed, and its
**Allow access** asks for it.

On a Mac whisper.cpp and FFmpeg are inside Loudio (27 MB), so only the speech model is downloaded.
`scripts/build-tools.sh` puts them there when the `.dmg` is made. Both are built from their authors' source: FFmpeg
with nothing but its own code in it, and whisper.cpp because its authors publish no program for macOS. The setup ends
with one second of silence for whisper.cpp to
hear: the first time it runs, macOS prepares the code for the graphics, about 10 s that the first dictation would
otherwise wait for.

On Ubuntu they are inside the `.deb` too, in `/usr/lib/Loudio/tools` (87 MB; the package is 46 MB). FFmpeg is built
from source on Ubuntu 22.04, so that it runs there and on anything newer. whisper.cpp is the build its authors publish,
which picks the code for the processor when it starts. They leave the graphics card out, and without it the snap was
twice as fast, so `libggml-vulkan.so` is built beside it. Its shader compiler is in no package of Ubuntu 22.04, so the
script takes conda-forge's. Where there is no Vulkan or no driver, the processor is used, without an error. A new Ubuntu
has no `curl`, which Loudio downloads with, so the package asks for it. Setup ends with the second of silence here as
well: the first run prepares the code for the graphics, about 5 s.

The time for the same recording, `small`, on a Ryzen 7 5700U with its built-in graphics:

| Recording | The snap | Loudio's own | Loudio's own, processor only |
| :-- | :-- | :-- | :-- |
| 5 s | 2.4 s | 2.2 s | 3.6 s |
| 11 s | 2.9 s | 2.7 s | 3.7 s |
| 44 s | 6.2 s | 5.9 s | 8.6 s |

On Ubuntu the desktop asks two things after **Allow access**: the key to hold, and whether Loudio may type. Loudio has
it ask for the key first and for typing once that is chosen. GNOME calls typing Remote Desktop: **Share** stays grey
until **Allow Remote Interaction** is on. A no is kept: it is asked again only after **Allow access**.

On Windows these are downloaded:

| Part | Size | For |
| :-- | :-- | :-- |
| whisper.cpp 1.9.6 | 9 MB | Turning speech into text |
| FFmpeg 9.1 | 37 MB (119 MB on an older Windows 10) | Audio files, and the sound of notes |
| A speech model | 78 MB `tiny`, 148 MB `base`, 488 MB `small` | Hearing. `small` is suggested, or `base` with less than 6 GB of memory |
| Microsoft's runtime files | In the setup file, under 1 MB | whisper.cpp, llama.cpp and the speaker engine do not start without them |

- Everything goes into Loudio's own folder, in fixed versions, checked against the digest their authors
  publish. No package manager, administrator rights, Node.js or Python are needed. On Windows the person's own
  Python is never used; on macOS and Linux it is, where it can make a private environment.
- A lost connection is waited out, and what has arrived is kept.
- The rest comes with what needs it: Chat and Code have one button for the suggested model, and any
  chat or rewriting model brings llama.cpp (39 MB on Windows, 37 MB on Linux, 17 MB on macOS) along, speaker labels bring their engine, and OpenAI Whisper brings a Python of its own.
- **Not now** opens Loudio without them. Nothing is downloaded unasked, and **Action needed** stays in
  the sidebar.
- **Repair** (Windows), beside Re-check, downloads whisper.cpp and FFmpeg again over the ones that are there. On
  macOS installing Loudio again does that.
- On a new Mac `/usr/bin/python3` only opens a window that offers Apple's developer tools. Loudio does not start it
  until those are installed.
- On Windows, uninstalling Loudio removes the tools and models it downloaded into its own folder. What OpenAI Whisper
  and the translation model keep in the person's `.cache` folder stays. Notes, History, settings and speech models the
  person added themself stay, unless **Delete the application data** is ticked. Opening the setup file
  of any version over an installed Loudio keeps all of it, models included.
- Loudio needs the internet for this once. Windows warns about an unknown publisher, because the setup
  file is not signed: press **More info**, then **Run anyway**.

What each system still lacks for this:

| # | Problem | Windows | macOS | Linux |
| :-- | :-- | :-- | :-- | :-- |
| 1 | whisper.cpp needs Microsoft's runtime files, which a new Windows does not have | Solved: in the setup file | Not needed | Not needed |
| 2 | Installing depends on a package manager that may be missing, and brings whatever version is newest that day | Solved | Solved | Solved |
| 3 | Every tool has its own Install button; there is no one step for all of them | Solved | Solved | Solved |
| 4 | The first start downloads the speech model, 488 MB for `small`, before it asks | Solved | Solved | Solved |
| 5 | The rewrite helper kept running when Loudio was closed by force, and kept its files locked | Solved | To check | Its own copy is stopped at the next start |
| 6 | Uninstalling Loudio leaves what it downloaded | Solved, but for the `.cache` of OpenAI Whisper | The tools go with Loudio; the models stay | Open |
| 7 | llama.cpp's build for macOS needs 13.3, and Loudio runs from 13.0 | Not needed | Open: on 13.0 to 13.2 a chat or rewriting model says that llama-server does not start | Not needed |

A build made without `scripts/build-tools.sh`, as while developing, has no tools inside. It uses the ones that are
installed, and shows a card with **Install** for each that is missing.

**Source.** `components/readiness/`, `useSystemReadinessWizard.ts`, `system_readiness.rs`,
`own_tools.rs`, `scripts/build-tools.sh`, `tauri.tools.conf.json`, `windows_tools.rs`, `download/archive.rs`,
`build.rs`, `windows/installer.nsh`,
`bootstrap.rs`, `binaries.rs`, `versions.rs`, `install_progress.rs`, `install_flavor.rs`.

**Check it.** `cargo test --lib -- versions:: install_progress:: install_flavor:: own_tools::`.
`bash scripts/build-tools.sh && bash .github/scripts/try-tools.sh` has the tools hear a sentence. Then open Loudio on a
Mac without Homebrew, or after `brew uninstall ffmpeg whisper-cpp`, with no speech model, and press **Set up Loudio**.
On Ubuntu the same after `sudo apt-get remove ffmpeg` and `sudo snap disable whisper-cpp`.

**The tools by themselves**, on an M1: they read 12 kinds of sound and video file, and gave the same text as Homebrew's
copies at the same speed (1.0 s for 5 s of speech, `small`).

### The clean install: how it is tried

Done on a Mac (macOS 27.2.1) and on Ubuntu (26.04.1, GNOME 50) on 17 December 2026. Write down the time of every step,
the programs that start, the files that appear, and Loudio's own log.

**On the Mac**

| Step | On the Mac | Came out |
| :-- | :-- | :-- |
| 1. Build | Tools, then the app with them inside, signed as a release is | 24 MB disk image |
| 2. Back up | Quit Loudio; copy its data, web storage, cache and the app; compare file by file | 25,464 files, all the same |
| 3. Uninstall | Move all of that away, do not delete it; take its permissions away; hide the tools of the package manager | Nothing of Loudio left |
| 4. Install | Open the disk image, drag Loudio to Applications | **Problem 1** |
| 5. First start | Open it | One page with one button, after 5 s. Nothing downloaded |
| 6. Set up | Press the button; quit at 13%; open again; press again | It went on from 13%. Dictation on at the end |
| 7. Allow | **Allow access** on Home | **Problems 2, 3 and 4** |
| 8. Dictate | With the Bar, and by holding `fn` | Typed in TextEdit, 15 words 3 s after the end |
| 9. A file | An `.m4a` in History | Word for word, 1 s |
| 10. Update | Put a newer build over it | Data and permissions stayed |
| 11. Chat | Ask something with a model there, and no llama.cpp on the computer | **Problem 5** |
| 12. Put back | Quit; move the data back; compare again; link the package manager's tools | All the same as before |

| # | Problem | Solved by |
| :-- | :-- | :-- |
| 1 | The disk image asked to agree to the licence before it opened | No licence window on macOS: `licenseFile` is off in `tauri.macos.conf.json` |
| 2 | After the microphone was allowed, nothing happened for 60 s | Loudio asks in the way that tells it the answer |
| 3 | System Settings opened at a list without Loudio in it | The list it is in comes first |
| 4 | With everything allowed, Loudio said "Not allowed yet" until it was opened again by hand | It asks with a copy of itself, and starts again by itself: 2 s after the yes |
| 5 | Chat said "llama-server is not installed or does not start", without a button | It says what is missing, with **Download it (17 MB)**. Six seconds later it answered |

All five were solved, and tried again on the same Mac.

Not tried on a Mac: one that never had Loudio or developer tools, the warning of macOS about an app that Apple has not checked
(a downloaded disk image gets it, one built here does not), macOS 13 to 26, and OpenAI Whisper's own Python.

**On Ubuntu**, three times: the first two found the problems, the last one had none left on the way to a dictation.

| Step | On Ubuntu | Came out |
| :-- | :-- | :-- |
| 1. Build | `build-tools.sh`, `try-tools.sh`, then the `.deb` with the tools inside | 46 MB. **Problem 1** |
| 2. Back up | Quit Loudio; copy its data and the GNOME extension; compare file by file | 28,633 files, all the same |
| 3. Uninstall | Move the data away; `apt-get remove ffmpeg loudio`; `snap disable whisper-cpp`; have the desktop forget the key and the permission to type | Nothing of Loudio left |
| 4. Install | Double-click the `.deb`, **Install**, **Open** | 5 s, one password. **Problem 2** |
| 5. First start | **Open** in the Software app | One page with one button, after 1 s. Nothing downloaded |
| 6. Set up | Press the button; quit at 37%; open again; press again | It went on from 37%. Dictation on at the end. **Problems 3 and 4** |
| 7. Allow | **Allow access** on Home | **Problems 5 and 6** |
| 8. Dictate | By holding `fn`, into Text Editor | 10 words, 2 s after the end |
| 9. A file | An `.m4a` in History | Word for word, 3 s |
| 10. The Bar | **Install** in Settings, then log out and in | **Problem 7** |
| 11. Update | Put a newer build over it | Data, model and permissions stayed |
| 12. Take access away | With Loudio closed, then open it | **Problem 8** |
| 13. OpenAI Whisper | Without `python3-venv` | It got its own Python, and heard the recording word for word. **Problems 9 and 10** |
| 14. Restart | Restart the computer | The key, the permission and the Bar came back without a question, and it dictated |

| # | Problem | Solved by |
| :-- | :-- | :-- |
| 1 | A long recording took more than twice as long as with the snap | The part for the graphics card |
| 2 | A new Ubuntu has no `curl`, and nothing could be downloaded. Not seen on this computer, which has it: found by comparing the programs that start with the list of packages of Ubuntu 22.04, 24.04 and 26.04 | The package asks for it |
| 3 | The first dictation would have waited 5 s for the graphics | Setup prepares them, as on the Mac |
| 4 | After a restart, the model chosen before was called "Suggested" | The mark goes by the computer |
| 5 | Home spoke of a list that only macOS has, and called dictation ready before typing was allowed | Its own words on Linux; what is missing comes first |
| 6 | Both questions opened at once, one over the other, and nothing said that "Remote Desktop" means typing | One after the other; Home and Settings say what to switch on |
| 7 | The Bar never came back once it was switched off in GNOME | **Install** switches it on; Settings has **Turn on** |
| 8 | Both questions came up by themselves, and the key again at every start after a no | In order, and a no is kept |
| 9 | 4 GB for NVIDIA cards came along, on a computer without one | PyTorch for the processor, and no `triton`: 1.4 GB in all |
| 10 | No percentage | One for all of it |

A person has to answer the desktop's questions and give the password or fingerprint. No tool can, and none should.

Not tried on Ubuntu: a computer that never had Loudio or developer tools, Ubuntu 22.04 and 24.04, another desktop than
GNOME, a computer with an NVIDIA card, and **Cancel** in the desktop's question about the key.

---

## 24. Updates and installing

**Purpose.** Keep Loudio current without downloading an installer again.

**Behaviour**

- Checked at start and every 24 hours (looked at once an hour, since timers stop while a computer
  sleeps). The check has 30 s, the download 10 minutes. A failure is only logged.
- Downloaded quietly, then a banner: "Loudio 1.1.0 is ready to install." with **Restart to update**.
  Nothing installs without that click.
- While a file or a note is being worked on, the button waits: "Finish the current task first."
- Every update is checked against Loudio's updater key.
- A version with a `-` in it (alpha, beta, rc) follows its own feed. Stable installs never see one.
- System Readiness has the same by hand: **Check now**, **Update**, **Restart now**.
- Run from the disk image on macOS, a red line asks you to move Loudio to Applications: it can neither
  update nor keep its permissions there.
- Data from older names of the app is moved over once, at start.

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Package | `.dmg`, Apple Silicon, macOS 13 or later | `.deb`; snap | NSIS installer, from v1.1.0-alpha.8 on | Debug APK |
| Updates itself | Works: install, then **Restart** | `.deb` works: install, then **Restart**. Snap: the store does it | Works: one click installs it, and Loudio starts again by itself | Not built |
| Signing | Loudio's own certificate, so permissions stay. Not notarized: the first start needs Open Anyway | | None | None |

**Settings.** Automatic updates, kept in the window's storage as `loudio:update:auto:v1`.

**Source.** `useAutoUpdate.ts`, `useAppUpdate.ts`, `AppUpdateCard.tsx`, `UpdateReadyBanner.tsx`,
`lib.rs` (the feed), `tauri.conf.json`, `.github/workflows/release.yml`, `legacy_migration.rs`.

**Check it.** Install an older build, open it, wait for the banner.

---

## 25. Help and About

**Help** shows each feature with a drawing, the commands you can say, where Loudio keeps things on this
computer, a short word list, and the steps a dictation goes through. The key it names is right Ctrl on
Windows.

![Help](screenshots/guide/app-help.png)

| Help topic | In this guide |
| :-- | :-- |
| Dictation, in any app | [4](#4-dictation-in-any-app) |
| Transcribe a file (shown where there is no dictation) | [7](#7-transcribe-a-file-in-history) |
| Tone | [13](#13-tones) |
| Notes for calls and meetings | [8](#8-notes-for-calls-and-meetings), [9](#9-import-a-recording-into-notes) |
| Snippets | [12](#12-snippets) |
| Dictionary | [10](#10-spelling-learning-hints-and-fixes), [11](#11-dictionary) |
| Models | [20](#20-models) |
| Private by design; Where Loudio keeps things | [26](#26-privacy-and-what-is-stored) |
| Edit selected text | [14](#14-editing-selected-text-by-voice) |
| Punctuation by voice; Layout | [15](#15-punctuation-and-layout-by-voice) |
| Words Loudio uses: the Bar, hands-free | [16](#16-the-bar), [4](#the-gesture-rules) |
| How a dictation becomes text | [5](#5-from-sound-to-text-the-steps) |

**About** (Settings → About) shows the logo, version, what it does, the MIT licence, and links. Only a
fixed list of links can be opened (`LINKS` in `commands.rs`, and the models' own pages).

**Source.** `HelpPage.tsx`, `AboutLoudio.tsx`, `DictationSteps` in `ModelsHelp.tsx`, `locations.rs`.

---

## 26. Privacy and what is stored

Everything stays on the computer, unless you approve an issue for GitHub ([section 34](#34-hindsight)). No account is
needed, and there is no telemetry. Loudio itself uses the internet only to download models and tools, to check for updates,
and to post such an issue.

The folder, called "data folder" here:

| System | Data folder |
| :-- | :-- |
| macOS | `~/Library/Application Support/io.github.sudsarkar13.loudio/` |
| Linux | `~/.local/share/io.github.sudsarkar13.loudio/` |
| Windows | `%APPDATA%\io.github.sudsarkar13.loudio\` |

| In it | Holds | Deleted |
| :-- | :-- | :-- |
| `settings.json` | Settings, Dictionary, Snippets | Never by Loudio |
| `history/<id>.json` | One dictation or file, text only | By you; the oldest past 2,000 |
| `notes/<id>.json` | A note's text, and what Loudio first wrote of each line you corrected | By you |
| `notes/<id>.m4a` | A note's recording | By you. **Never by Loudio** |
| `chats/<id>.json` | A chat or task: messages, steps, changes shown | By you |
| `chats/undo/<id>/` | Files as they were before each change | With the chat |
| `documents/<chat id>/` | Documents a chat made | With the chat, to the Bin |
| `browser/` | The browser's cookies and cache. On macOS 14 and later the system keeps them, apart from everything else | By you: the browser's ⋯, **Sign out everywhere and clear** |
| `projects.json` | The folders you opened: name and place | When you take one off the list |
| `Loudio for Google Meet/` | The Chrome extension, once set up | By you |
| `examples.json` | Training examples, if switched on | By you; the oldest unapproved past 5,000 |
| `runtime/models/` | Speech and rewriting models | By you |
| `runtime/speakers/` | Speaker engine and models | By you |
| `runtime/llama/` | Linux: the rewriting engine | |
| `runtime/python-venv/` | The Python engine | |
| `runtime/work/` | Sound while it is turned into text | Right after; leftovers of a crash at the next start |
| `runtime/output/` | Recordings of the old Studio | By you |
| `logs/loudio.log`, `.log.1` | What happened, and errors. At most about 4 MB. It can hold a learned word pair, and a summary the model got wrong; never a transcript | Replaced when full |
| `hindsight/notes.json` | What went wrong or was slow and how often, how often each feature worked and failed, the counts of the last 60 days, the feedback you wrote, and the issues you changed or decided. No dictated words, and none from a chat | By you, one by one; what was noted from a chat, with the chat; the oldest past 300, never your feedback |
| `hindsight/pictures/` | The pictures you added to feedback and issues, made smaller, without place and camera details; and pictures of Loudio's own window when something failed, with your text covered | With their note, or when you take them out of the issue |
| `hindsight/github.json` | How issues get to GitHub, and the name you are signed in with there. No key | The name by signing out; the way when you choose the other |
| Keychain (Mac), Credential Manager (Windows), keyring (Linux): "Loudio: GitHub" | The key of your sign-in to GitHub, for the issues of Loudio's repository only | When you sign out, or GitHub no longer takes it |
| `hindsight/for-github/` | Copies of an issue's pictures, for you to drag into GitHub's page | When you say you posted it, and at the next start |
| `hindsight/running.json` | That Loudio runs, to notice a crash | When Loudio quits |
| `readiness/` | What was installed at the last check | |
| `dictation-linux.json` | Linux: shortcut and typing permission | |

**Reading other apps.** Only the field you dictate into, through Accessibility on macOS and the GNOME
extension on Linux: before typing, for 90 s after when learning
is on, and the selection when you give an instruction. Password fields are never read, and a dictation typed
into one is kept out of clipboard history apps, History and training examples. Paste last dictation can
still type it again until the next dictation or until Loudio quits. On GNOME a
terminal counts as one while a program in any of its tabs asks for a password, as `sudo` and `ssh` do:
Loudio looks at whether the terminal shows what is typed. What cannot be told apart is saved: a password
asked for on another computer over `ssh`, or inside `tmux`, and on macOS any in a terminal. On Linux this needs
version 7 of the GNOME extension, which types the password itself: clipboard history apps there keep
everything copied. Chrome, GTK 4 apps and GNOME's own prompts say which field is a password.

**Reading keys.** The listener passes on three things: the dictation key, Escape, or "another key". Never
which, except to the window where a dictation key is chosen, while that is open and in front. It holds back
only the keys of a shortcut that would write or open something, and on macOS it can only listen unless such
a key is chosen.

**The local model server** listens on `127.0.0.1` only, on a port chosen at each start.

**Names from Google Meet** come in on `127.0.0.1:47823`, open only while a note is being taken and only to
Loudio's own extension. The extension may run on Meet pages and contact this computer, nothing else.

**Development builds** have one more door, the agent bridge: a local port with a token, so a coding agent can
see and drive the window. It is left out of release builds (`agent_bridge.rs`).

---

## 27. Design and animation

How Loudio looks and moves, with the exact numbers, so another system can draw the same thing. The values are
in `app/globals.css` and, for GNOME, in `gnome-extension/loudio-bar@sudsarkar13.github.io/`.

**The idea:** dark, calm glass. One accent colour, blue. Green, amber and red only mean good, careful and
wrong. Motion is short (under a quarter of a second), comes from below, and settles with a small give. Nothing
moves without a reason, and nothing takes the keyboard.

### Colours

| Name | Value | Used for |
| :-- | :-- | :-- |
| `--bg` | `#0d1117` | Page background, under two soft blue glows (`#1d3048` top left, `#15273d` top right) and a fade from `#0b111b` |
| `--panel` | `#161b22` | Cards and lists |
| `--panel-2`, `--panel-3` | `#1c2430`, `#202938` | Raised parts |
| `--text` | `#e6edf3` | Text |
| `--text-muted` | `#9da7b3` | Hints |
| `--text-faint` | `#7d8792` | Group titles |
| `--border`, `--border-soft` | `#2c3542`, `#242d38` | Lines |
| `--focus` | `#2f81f7` | The accent: switches, focus, chosen things |
| Light blue | `#58a6ff` | Level bars, the chosen tone, links |
| `--success` | `#2ea043` | Done, learned |
| `--warning` | `#d29922` | Careful |
| `--danger` | `#f85149` | Errors, recording |
| Glass | `rgba(30,39,52,.62)` to `rgba(20,26,35,.52)`, border `rgba(255,255,255,.08)`, blur 18 px | Cards |

There is no light theme. The window is always dark.

### Type, shape and layout

| | Value |
| :-- | :-- |
| Font | Inter, then the system's own |
| Page title | 1.5 rem. Card title 1.05 rem. Hints 0.84 rem |
| Group titles | 0.68 to 0.74 rem, capitals, letters spaced 0.08 em |
| Corners | Cards 12 to 14 px, buttons 8 px, sidebar items 9 px, Settings 16 px, pills and chips fully round |
| Sidebar | 272 px wide, tinted. It slides in 280 ms, `cubic-bezier(0.4, 0, 0.2, 1)`, and the title beside it stays where it is. Hidden, it opens over the page while the pointer is on its button or on it (`useSidebarPeek.ts`) |
| Window size | Going from Voice to Chat or Code fills the screen (maximised, not full screen). Nothing else changes the size by itself. On a Mac the green button does the same as the expand button elsewhere (`mac_window.rs`); full screen is in the View menu |
| Page | At most 820 px wide, centred |
| Settings panel | At most 920 × 660 px, over a dimmed, blurred page |
| Switch | 42 × 24 px, knob 18 px, moves 18 px |
| Icons | Lucide, 13 to 18 px in lists and buttons, also in the Bar on GNOME |
| Narrow window (760 px or less) | The sidebar becomes a row of icons at the bottom |
| Focus | A 2 px blue outline, 2 px away |

### The Bar, measured

| Part | Size and look |
| :-- | :-- |
| Window | 380 × 280 points, see-through, bottom centre. The Bar sits 12 above its lower edge, so pointing at it does not bring up a hidden Dock |
| Dash | 46 × 6, fully round, `rgba(20,26,35,.72)`, border `rgba(255,255,255,.28)`, blur 10 |
| Dash while taking notes | A 14 × 14 red dot (`#f85149`) |
| Hint pill | 0.8 rem, padding 0.45 × 0.9 rem, `rgba(10,14,20,.94)` |
| Buttons | 40 × 40 round, the microphone 56 × 40, 6 apart, 8 under the hint |
| Button pointed at | The same |
| State pill | Padding 0.55 × 1.05 rem, 0.82 rem text, `rgba(14,19,28,.94)`, shadow 0 6 22 |
| Pill border | Listening blue `rgba(47,129,247,.6)`, done green `rgba(46,160,67,.6)`, error red `rgba(248,81,73,.6)`, working white at 16% |
| Level bars | 9 bars, 3 × 22, 3 apart, `#58a6ff` |
| Dots | 3 dots, 6 × 6, 4 apart, `#9da7b3` |
| Tip and offer | At most 260 wide, corners 12, border `rgba(88,166,255,.35)` |
| Learned card | 340 wide; the text box is at most 6.2 lines high and scrolls |
| Marks in the card | Fixed: green at 30%. Left: amber at 30%. GNOME: `#1c4a2b` and `#5a4416`, solid |

### Every animation

Easing names: **out** = `cubic-bezier(0.2, 0.8, 0.2, 1)`, quick then gentle. **spring** =
`cubic-bezier(0.3, 1.35, 0.5, 1)`, goes slightly past the end and comes back.

| What | From → to | Time | Easing | On GNOME |
| :-- | :-- | --: | :-- | :-- |
| Dash appears | Invisible, 60% wide → full | 220 ms | out | The same |
| Bar opens; a card appears | Invisible, 6 lower, 92% → in place, 100% | 200 ms | spring | The same; opacity does not overshoot |
| Bar closes | At once; the dash then grows in | | | The same, 60 ms after the pointer leaves |
| Dash gives way to the panel | At once | | | The same |
| Button pointed at | Colour and border | 140 ms | ease | At once |
| Button pressed | Shrinks to 92% | 120 ms | ease | The same |
| Dots while working or learning | Opacity 30% → 100% → 30%, each dot 150 ms after the one before | 1 s, repeats | ease-in-out | The same |
| Notes dot pulses | A ring from 0 to 10 px, 55% → 0% | 1.6 s, repeats | ease-out | The same, at 12 steps a second: at the full rate it took 8% of a processor core for the whole call, so about 4% |
| Page opens | Invisible, 6 lower → in place | 220 ms | out | The same page |
| Settings opens | Page dims | 180 ms | out | |
| | Panel: invisible, 8 lower, 97% → in place | 240 ms | spring | |
| Settings closes | Panel: 4 lower, 98%, fades | 150 ms | ease-in | |
| Switch | The knob slides 18 px | 220 ms | spring | |
| Buttons, rows, tabs pointed at | Colour and border | 140 ms | out | |
| Buttons, tabs, tone cards pressed | 97% | 120 ms | out | |
| Tone card pointed at | Up 1 px, blue border | 120 ms | out | |
| Frosted drop-down opens (Linux) | 4 higher, 98% → in place | 140 ms | out | |
| Its arrow | Turns 180° | 160 ms | out | |
| Model row arrow | Turns | 150 ms | ease | |
| Readiness ring | Fills | 520 ms | `(0.22, 1, 0.36, 1)` | |
| Readiness cards | 8 lower → in place, each 70 ms after the last | 520 ms | the same | |
| Work that cannot be measured | A band, 35% wide, crosses the track | 1.3 s, repeats | linear | |
| Update check | A dash runs round a figure of eight | 1.6 s, repeats | linear | |

**Reduced motion.** With "Reduce motion" on in the system, the dash, the Bar, the dots, the pulse, pages,
Settings, the drop-down and the readiness page do not animate. The dots stay at 70%.

### Frames

Dash appearing (220 ms):

![motion bar appear](screenshots/guide/motion-bar-appear.png)

Bar opening (200 ms). At 80 ms it is already a little past its final place, the "give":

![motion bar open](screenshots/guide/motion-bar-open.png)

Dots while working, half a round:

![motion dots](screenshots/guide/motion-dots.png)

The notes dot (1.6 s a round):

![motion notes pulse](screenshots/guide/motion-notes-pulse.png)

Settings opening (240 ms):

![motion settings](screenshots/guide/motion-settings.png)

### The level bars

They follow your voice, about 17 times a second. For each reading, 0 to 1:

```text
level  = min(1, sqrt(reading) × 1.4)                     quiet speech still moves them
target = max(0.12, level × (1 − 0.13 × steps from the middle))
height = 0.45 × height before + 0.55 × target            smooths the jump
```

The middle bar is the highest and each step outwards is 13% lower. At rest each is 12% of its full 22 points.
One word, reading by reading:

![motion levels](screenshots/guide/motion-levels.png)

---

## 28. What happens when: every scenario

Read from the code. Most were seen working during development on the Mac; they were not all tried again for
this guide.

### Dictating

| When | Loudio |
| :-- | :-- |
| The cursor is in no text field | Transcribes, sends ⌘V anyway, saves to History. The text stays on the clipboard, since it was not seen arriving |
| The field is a password | Types it, keeps it out of clipboard history apps, reads nothing, and saves it neither in History nor as a training example. The words stay as heard: no tone, no model |
| You switch app while it works | Types into the app that is in front when it is ready |
| The app does not show its text (a terminal, some Electron apps) | Types the text as it is, without fitting it, unless on GNOME it follows straight after another dictation. On macOS Electron apps are asked once, as dictation starts, to show theirs |
| You start again while it works | Ignored until it is done |
| The rewriting model is still loading | Types Light's text now |
| The rewrite changes a number or adds things | Types Light's text |
| You say a snippet in the middle of a sentence | No rewording; the snippet is typed exactly |
| You speak a language you did not choose | Heard again in your main language |
| Hardly any text comes back for what you said | Heard again without the Dictionary |
| You change language without a pause | That phrase stays in one language |
| Text is selected, and you say ordinary words | They replace the selection |
| Text is selected, and you give an instruction | The selection is edited. In a Linux terminal the words are typed |
| You talk for several minutes | Rewritten in parts; after a minute of that the rest is typed as you said it |
| Dictation is switched off while it works | The result is dropped |
| The speech model is not there | Downloads it once, then transcribes. A dictation gives up after 3 minutes while the download may go on |
| No internet, model there | Works as usual |
| The last dictation went to the wrong place | **Paste last dictation** |

### Learning

| When | Loudio |
| :-- | :-- |
| You fix a word within 90 s | Learns or notes it |
| You fix it after 90 s | Does not notice. Add it in the Dictionary |
| You correct a line of a note, at any time | Learns or notes each fix in it when you save |
| You press Enter in a chat | Stops watching; nothing learned |
| You fix two words far apart at once | Nothing learned. Fix one, wait for the card |
| You undo the fix before it settles | Nothing learned |
| You start dictating while the card shows | The card goes. The fix is saved |
| You press Fix it after changing other text | "Select the text and say “fix spelling”." |
| Loudio's window is closed | Learns the same |

### Notes

| When | Loudio |
| :-- | :-- |
| Headphones connect in the middle | The call's sound follows them; your voice stays on the chosen microphone |
| The chosen microphone is unplugged | Goes on with the system's |
| A sound stops arriving | Opens it again, fills the gap with silence |
| Nobody speaks for a long time | Nothing is written; recording goes on |
| You dictate during a note | Both work; your dictation is also in the note |
| You close the window | Goes on. Stop from the Bar or the tray |
| You quit Loudio | The note ends. What was heard and the sound are kept, and the sound is saved at the next start |
| You delete the note being taken | Recording stops and everything of it goes |
| Speaker labels are not downloaded | Lines say "Others" |
| The Meet extension is set up and you are on a Meet call | Lines have names, and the note lists who joined, spoke and stayed silent |
| The Meet page changed and speakers cannot be read | The names are listed; voices are Speaker 1, Speaker 2 |
| ffmpeg is missing | The text is written; the sound stays as plain files until ffmpeg is there |
| Too many or too few speakers were found | Say how many spoke, and **Label again** |
| A line is wrong | Double-click it and correct it, by voice or typing |
| The summary fails | The text stays, with **Write the summary again** |
| An update is waiting | It waits until the note is done |

### Files, models and the rest

| When | Loudio |
| :-- | :-- |
| A short `.m4a` is transcribed in History | Converted with ffmpeg first, then transcribed |
| A video is imported into Notes | Its sound is used |
| The network drops during a download | Waits and resumes |
| The disk is nearly full | Refuses before starting |
| The model in use is deleted | Speech: downloaded again at the next dictation. Rewriting: Light is used |
| Loudio is started twice | Shows the one running |
| The page crashes | "Something went wrong", with a button to load it again. Dictation is not affected |
| A settings file from an older version | Loads; new settings get their defaults |

---

## 29. Every code file, and how it behaves on the Mac

What each file does, how it behaves on a MacBook, and what is different elsewhere. `src-tauri/src/` is left out of
the Rust names.

### How fast it is on a MacBook

Measured on a MacBook with an Apple M1 and 8 GB of memory, macOS 27.2, whisper.cpp 1.9.6, speech model `small`.
From Loudio's own log, 82 transcriptions with text, 9 to 12 December 2026. Half were faster than the first number, nine in
ten faster than the second.

| Words | Speech to text | Tone and punctuation |
| :-- | :-- | :-- |
| 1 to 10 | 1.5 s, 2.0 s | 0.01 s, 1.8 s |
| 11 to 30 | 1.9 s, 4.7 s | 2.5 s, 3.2 s |
| 31 to 80 | 3.8 s, 4.8 s | 3.2 s, 4.8 s |
| More than 80 | 7.3 s, 17.8 s | 7.7 s, 12.5 s |

A rewrite (Clearer or Shorter) took 2.5 s in the middle. Without one the tone step took 0.01 s. The same numbers are
written for every job in `logs/loudio.log` with the scope `timing`, so any computer can be compared.

Other times noted in the code: loading the rewriting model takes 3 to 42 s, once; speaker labels take about a twentieth
of the recording's length; six phrases took 5.6 s in one split run.

### Dictation

| File | What it does | On the Mac, and in each case |
| :-- | :-- | :-- |
| `dictation/mod.rs` | Chooses the code for the system; the Bar's commands; the key names; the status Settings shows | All desktops share `machine.rs`, `fixes.rs` and `tips.rs`; macOS and Windows also `service.rs`, `bar.rs`, `learn.rs` and `typing.rs`. Android gets `unsupported.rs` |
| `dictation/own_field.rs` | The text box in use in Loudio's own window, told by its page | Asked before the system is, on every desktop |
| `dictation/fixes.rs` | What a correction teaches, and editing a selection: shared by every system that can dictate | Does not read or type itself. Each system gives it a way to |
| `dictation/shortcut.rs` | The dictation keys: every key's name and number on each system, what a setting means, what cannot be chosen, and the window that reads them | Old settings (`fn`, `rightOption`…) must keep working |
| `dictation/hold.rs` | When a shortcut of one to three keys counts as held, and which presses other apps do not get | Windows and macOS. Linux has the desktop do it |
| `dictation/machine.rs` | The gesture rules: hold, tap, double tap, hands-free, cancel, 20-minute limit | Pure, no system calls. The same everywhere. Never change it for one system |
| `dictation/service.rs` | The worker on macOS and Windows: starts and stops the recorder, transcribes, types or edits, shows the Bar | Looks at the clock every 60 ms. One job at a time; each job has a number, so a late result of an old one is dropped. A crash in a job is caught and shown |
| `dictation/macos.rs` | Listens for the key, asks for permissions, pastes, copies a selection | Listens only. The right-hand keys are told apart from the left. Waits 40 ms before ⌘V. Puts the old clipboard back only once the text is seen in the field |
| `dictation/windows.rs` | Listens for the key on Windows, presses Ctrl+V and Ctrl+C | Keeps the key from other apps while it is held, and gives it back when pressed with another key. Windows does not call it while a window of Loudio's is in front, unless the window library is told to let keys be (`set_device_event_filter` in `lib.rs`) |
| `dictation/typing.rs` | Pastes a dictation and puts the old clipboard back | macOS and Windows |
| `dictation/macos_field.rs`, `dictation/windows_field.rs` | Read the text field in use | Accessibility on macOS, UI Automation on Windows |
| `dictation/capture.rs` | Records the microphone with `cpal` | The default input, any sample rate, mixed to mono. Works with the window closed |
| `dictation/learn.rs` | What is done with the field on macOS and Windows: text around the cursor, the selection, and fixes to learn | macOS needs Accessibility. Electron apps are asked once to show their text. Password fields are never read |
| `dictation/bar.rs` | The Bar's window: where it is, the mouse, timers, cards | Turns the window into a panel that takes no focus. Reads the true screen area from AppKit; on an Intel Mac a less exact way |
| `dictation/tips.rs` | The nine tips | One after each dictation, if tips and the Bar are on |
| `dictation/bar/macos.rs`, `dictation/bar/windows.rs` | What the Bar needs of each system | On Windows its window is made on a thread of its own: made from a command, it never finished |
| `dictation/unsupported.rs` | Answers "not available" | Android |
| `dictation_jni.rs` | Lets the Android service call the engine | Android only |

| Linux file | What it does | Cases |
| :-- | :-- | :-- |
| `dictation/linux/mod.rs` | The same worker as `service.rs` | Notices on the desktop when the extension is not there |
| `dictation/linux/learn.rs` | Notices a fix and repairs what is left, through the extension | Finds the dictation by the words beside it |
| `dictation/linux/portal.rs` | The shortcut and the typing, through the desktop's portals | Asks once and remembers. Only starts what was allowed before, so no dialog comes out of the blue. A refused token is thrown away |
| `dictation/linux/field.rs` | The field being dictated into, and what was typed last for apps that do not tell | Kept in memory only, and forgotten after a password |
| `dictation/linux/terminal.rs` | Says whether a terminal is asking for a password | Reads `/proc` and the terminal's modes, in about 10 ms. Ubuntu's `sudo` is known by name, as it reads key by key like many other programs |
| `dictation/linux/recorder.rs` | `pw-record` or `parec`, with an 80 Hz filter | Neither there: "Recording needs pw-record (package pipewire-bin) or parec (package pulseaudio-utils)." |
| `dictation/linux/clipboard.rs` | Lends the clipboard for a paste and gives it back | Keeps formats and one picture. An app that does not hand over its copy in 0.7 s is not waited for |
| `dictation/linux/bar.rs` | The D-Bus service the extension talks to | If the extension leaves the bus, notices take over |
| `dictation/linux/extension.rs` | Installs and checks the extension | Compares every file, to offer an update |
| `gnome-extension/…/extension.js` | Loads `bar.js` under a new name each time | So an update works without logging out again |
| `gnome-extension/…/bar.js` | Draws the Bar, the learned card, the call offer and the tips in the shell; reads and changes the field in use | Moves with the dock and the screens; hides when Loudio quits; answers only Loudio |
| `gnome-extension/…/stylesheet.css`, `metadata.json` | Its look; the GNOME versions it is for | 48, 49, 50 |

### Speech and text

| File | What it does | On the Mac, and in each case |
| :-- | :-- | :-- |
| `transcription.rs` | Runs `whisper-cli`, downloads a speech model, hears a wrong language again, reads word times; the Python engine | Uses Metal on macOS. On Ubuntu a snap `whisper-cli` cannot see Loudio's folder, so files are linked into the snap's own. [Format limits](#7-transcribe-a-file-in-history) |
| `phrases.rs` | Splits at pauses | Compares with this recording's own quiet and loud parts, so a noisy room works |
| `speech.rs` | Is there a voice; was the text made up | Steady noise gave 0.00 s of voice in every clip tested |
| `vocabulary.rs` | Every rule on text: the hint, fixes, clean-up, marks, capitals, snippets, what can be learned | Pure. 48 tests. The same everywhere |
| `learned.rs` | Saves a correction to the Dictionary and tells the window | Used after a dictation and by notes |
| `spelling.rs` | Close spellings; the "fix spelling" commands | Uses `/usr/share/dict/words`, which macOS has |
| `rewrite.rs` | The rewriting models, `llama-server`, the tones and their checks, editing | Starts the server when wanted and stops it when not. The model stays in memory. On 8 GB of memory Loudio suggests Qwen2.5 1.5B |
| `rewrite/converse.rs` | A conversation with the same model: the answer as it is written, and the tools it asks for | The larger room is given back after 5 minutes |
| `rewrite/downloaded_engine.rs` | Downloads llama.cpp and checks it | Uses the graphics card: Metal on macOS, Vulkan on Linux and Windows where it can |
| `translation.rs` | NLLB-200, in Python | Only for targets other than English |
| `embedded_engine.rs` | whisper.cpp inside the app | Android only |
| `wav.rs` | Reads, writes and resamples sound | Everywhere |
| `commands.rs` | What the page can ask for; the order of tone, marks and snippets | If a tone fails, the plain text goes on |
| `examples.rs` | Training examples | Only while switched on |
| `history.rs` | History on disk | One file each, written whole and then moved, so a crash never leaves half of one |

### Notes

| File | What it does | On the Mac, and in each case |
| :-- | :-- | :-- |
| `notes/mod.rs` | Starts, records, transcribes, labels, saves, recovers | Two threads, one for you, one for the others. Opens a dead stream again. Asks for System Audio Recording the first time and waits up to 60 s |
| `notes/segmenter.rs` | Cuts sound at pauses as it arrives | Pure |
| `notes/voice.rs` | The voice detector, Silero VAD, run in Rust | The model is in the app (`assets/silero-vad.bin`); nothing to download |
| `notes/speakers.rs` | Downloads and runs sherpa-onnx; splits lines where the voice changes | Checked by SHA-256. Apple Silicon, Intel Mac, Linux and Windows on 64-bit Intel and AMD. Not Linux on ARM |
| `notes/people.rs` | Hears from the Meet extension, gives voices names, lists the people | The same on every desktop. `MEET_CALL=<folder>` runs the matching on a real call |
| `browser-extension/` | The Chrome extension: `meet.js` reads the page, `background.js` sends | Built into the app. `people.rs` checks that its id and port agree |
| `notes/correct.rs` | Saves a corrected line, finds what it teaches, changes the same mistake elsewhere | The same on every desktop |
| `notes/relabel.rs` | Labels a finished note again as a given number of people | Takes the right channel of the recording with ffmpeg; its file is deleted after, or at the next start |
| `notes/summarize.rs` | Title, summary, decisions, actions; drops what was not said | Asks again once if the answer cannot be read |
| `notes/store.rs` | Notes on disk; echo removal | Only names Loudio made can be opened, so a name cannot point outside the folder |
| `notes/import.rs` | A note from a file | Two pieces wait at a time, so a long file does not fill memory |
| `notes/meetings.rs` | Sees a call start and end | macOS 14 or later, and Linux through `linux_calls.rs`. On Windows from its list of apps using the microphone |
| `notes/linux_calls.rs` | Says which call app uses the microphone | Linux only. Without `pw-dump` it never finds a call |
| `notes/linux_capture.rs` | Records both sounds on Linux | Linux only |

### Chat and Code

| File | What it does | Cases |
| :-- | :-- | :-- |
| `work/mod.rs` | What the page can ask for; one answer at a time | The model is given back whatever happens |
| `work/engine.rs` | Asks the model, checks and uses tools, waits for the OK, undoes, shortens | The rules are here, not in the prompt |
| `work/files.rs` | Reading and changing files in one folder | Every path is checked; nothing outside, no link out, no `.git` |
| `work/browsing.rs` | The browser as the model may use it: asks, hands over, tells | The OK is for one label; a page that changes it is asked about anew |
| `work/servers.rs` | A project's dev server, and Loudio's own for plain pages | Stopped with Loudio. Only the person can start one |
| `browser/mod.rs` | The browser in the window, and what Loudio asks of a page | Not a web view of Tauri's: see [The browser](#the-browser) |
| `browser/rules.rs` | What is free, what is asked, what only the person does | Pure |
| `browser/page.js`, `annotate.js` | Read and use a page, with the blue cursor; the bar to draw and write | Run in the page, and never trusted |
| `browser/linux.rs` | Puts the browser over Loudio's page on Linux | Linux only |
| `work/projects.rs` | The folders the person opened | Not a whole home folder, nor Loudio's own |
| `work/chats.rs` | Chats on disk, and files as they were before a change | |
| `work/diff.rs` | What a change does, line by line | Pure |
| `components/home/WindowBar.tsx`, `useTrail.ts` | The top row; where back and forward lead | Linux draws the window buttons, macOS its own |
| `components/work/` | The screens: `WorkArea`, `WorkSidebar`, `ChatView`, `Composer`, `Messages`, `ProjectPage`, `FileTree`, `FileEditor`, `DocumentsPage`, and small parts | |
| `lib/tauri/work.ts`, `app/work.css` | Their calls to Rust; their styles | |

### The app, tools and storage

| File | What it does | On the Mac, and in each case |
| :-- | :-- | :-- |
| `main.rs`, `lib.rs` | Start, the list of commands, the update feed, quitting | Quitting stops downloads and the model server |
| `tray.rs` | The icon, its menu, the Dock, login, bringing the window forward | [Section 17](#17-the-menu-bar-icon-and-its-menu) |
| `models.rs` | The settings and their defaults | Old files load: every new field has a default |
| `model_info.rs` | The Models page: sizes, fit, suggestions, choose, delete | Reads the memory with `sysctl`; Linux `/proc/meminfo`; Windows asks the system |
| `download.rs`, `download/split.rs`, `download/pause.rs` | Downloads that resume | macOS: one connection with `curl`. Linux and Windows: eight, with Pause |
| `download/archive.rs` | A tool's archive: downloaded, checked, unpacked, put in place of the old one | macOS, Linux and Windows |
| `disk.rs` | Refuses a download that would fill the disk | Keeps 2 GB free |
| `binaries.rs` | Finds ffmpeg, whisper, Python, Homebrew | Looks in `/opt/homebrew/bin` and `/usr/local/bin` itself, because an app opened from the Dock does not get the terminal's PATH |
| `bootstrap.rs` | Looks at start whether everything is there | Downloads nothing: the setup page offers it |
| `own_tools.rs` | Finds the whisper.cpp and FFmpeg inside Loudio, after any the person installed; Loudio's own Python | macOS; on Linux once the `.deb` has the tools |
| `system_readiness.rs` | The checks, the setup offer, installs and updates | Homebrew, apt and snap only in a build without its own tools; Loudio's own downloads on Windows |
| `versions.rs`, `install_progress.rs`, `install_flavor.rs` | Read versions and progress; know a snap or Flatpak | Only stable versions are offered |
| `process.rs` | Runs programs and passes on their output | |
| `paths.rs`, `locations.rs` | Where everything is | Shown in Help |
| `diagnostics.rs` | The log | Two files of 2 MB. Each line is written in one go |
| `hindsight/mod.rs` | Listens to the log, and is told how steps, answers and dictations went | [Section 34](#34-hindsight) |
| `hindsight/features.rs` | What Loudio can do, and the lines that say a feature worked or failed | `build.rs` takes the systems from section 2 |
| `hindsight/book.rs` | The notes, the counts, and what is slow on this computer | |
| `hindsight/report.rs` | What a day was like and how each feature does, in words made from the counts | No model takes part |
| `hindsight/issue.rs` | Which notes are ready for GitHub, and their title and text | No model takes part |
| `hindsight/write.rs` | Your own feedback, tidied by the rewriting model, and what is refused of that | Only when you press for it |
| `hindsight/post.rs` | Posts an approved issue, or makes the address of GitHub's filled-in page; looks for private words; takes back | Safe to try again: a hidden mark finds what is there already |
| `hindsight/github.rs`, `hindsight/key.rs` | Signing in by a code, the requests, and the key in the system's store | `CLIENT_ID` is the GitHub App's, "Loudio Hindsight", and no secret; `PICTURES_ISSUE` is empty until its job is active |
| `hindsight/account.rs` | The commands for both ways, and the names to look for | |
| `hindsight/shot.rs` | A picture of Loudio's own window, from its web view | Not covered yet: `lib/window-shot.ts` does that before it is kept |
| `hindsight/page.rs` | What the page reads, feedback, issues and their pictures, deleting | Only a JPEG of at most 3 MB is kept, and only a picture that a note has is read |
| `hindsight/said.rs` | Requests, problems and wishes in a message | English only |
| `hindsight/words.rs` | Takes places, addresses, quotes and long numbers out of a reason | |
| `hindsight/ended.rs` | Whether Loudio was quit or just stopped | The Mac's start number; Linux the start and login; Windows the login |
| `legacy_migration.rs`, `recordings.rs` | Carry over data from older names; the old Studio's recordings | Never overwrite, never delete by themselves |
| `agent_bridge.rs`, `scripts/agent-bridge-mcp.mjs` | Lets a coding agent see a development build | Not in releases. Its page half works only under `tauri:dev`: in a debug app made with `tauri build --debug`, the screenshot and the log work, and state and navigation do not |

### The window

| File | What it does | Cases |
| :-- | :-- | :-- |
| `app/layout.tsx`, `app/page.tsx`, `app/bar/page.tsx` | The two pages | Static files; no server |
| `app/globals.css` | Every style and animation | [Section 27](#27-design-and-animation). It still holds styles of the old Studio |
| `components/TranscriptionStudio.tsx` | The window: pages, notices, setup, updates | Opens setup by itself once per start if something is missing |
| `components/AppErrorBoundary.tsx` | What shows if the page crashes | A Reload button; the error is logged |
| `components/bar/BarOverlay.tsx` | The Bar's page | macOS and Windows |
| `components/home/AppShell.tsx`, `nav.ts`, `parts.tsx` | Sidebar, headers, rows, switches | |
| `components/home/pages/`: `HomePage.tsx`, `HistoryPage.tsx`, `NotesPage.tsx`, `DictionaryPage.tsx`, `SnippetsPage.tsx`, `TonePage.tsx`, `ModelsPage.tsx`, `HelpPage.tsx`, `SettingsPage.tsx`, `ExamplesPage.tsx` | One file per page | Described in each section above |
| `components/home/pages/HindsightPage.tsx`, `components/home/hindsight/`, `lib/pictures.ts`, `lib/window-shot.ts` | The Hindsight page, its button, a note, an issue, feedback; a picture made smaller; a picture of the window with private text covered | [Section 34](#34-hindsight) |
| `components/home/SidebarGrip.tsx` | Dragging the sidebar wider or narrower | [Section 33](#33-chat-and-code) |
| `components/home/SettingsDialog.tsx` | Settings over the page | Escape, ×, or a click outside |
| `components/home/GlassSelect.tsx` | The frosted drop-down | Linux, where the system's cannot be styled |
| `components/home/Selection.tsx`, `WordFileButtons.tsx`, `OlderRecordings.tsx`, `RewriteEngine.tsx`, `ModelsHelp.tsx`, `ModelScoreboard.tsx`, `AboutLoudio.tsx` | Parts of the pages | |
| `components/home/TranscriptLine.tsx` | One line of a note, and the box to correct it | Every desktop. The hint names the dictation key where there is one |
| `useOwnField.ts` | Tells dictation which text box is in use, its cursor and selection | Every desktop |
| `useDictationStatus.ts` | Can Loudio dictate here, and what is missing | Looks again every 2 s while access is missing, and when the window comes to the front |
| `useHistory.ts`, `useNotes.ts`, `useExamples.ts` | The lists | Read again by themselves when something changes |
| `useRewrite.ts`, `useSpeakerLabels.ts` | Is the rewriting or speaker engine there; its download | |
| `useDownloads.ts` | Running and paused downloads, looked up once a second | Linux and Windows; always empty on a Mac |
| `useBarExtension.ts` | Is the GNOME Bar installed, looked up every 3 s | Linux |
| `components/readiness/OneClickSetup.tsx` | The one button that sets up everything | Where `setup` is in the report: macOS, Windows and the snap, not a build without its own tools |
| `components/readiness/SystemSetup.tsx` | The System Readiness page | [Section 23](#23-system-readiness) |
| `ReadinessCheckCard.tsx`, `ReadinessStatusRing.tsx`, `summary.ts` | One tool's card; the ring; what the ring says | Only required tools count |
| `ReadinessDriftBanner.tsx` | "1 system update is available." | Can be closed for the session |
| `AppUpdateCard.tsx`, `useAppUpdate.ts` | Updating Loudio by hand | [Section 24](#24-updates-and-installing) |
| `components/transcription-studio/hooks/useRuntimeBootstrap.ts` | Loads the settings and saves every change | Does not save before it has read them. Source of [the model problem](#20-models) |
| `…/useSystemReadinessWizard.ts`, `useAutoUpdate.ts`, `useDesktopMenuBindings.ts`, `useAgentBridge.ts` | Readiness, updates, menu and shortcuts, the agent bridge | |
| `…/useAudioPreviewPlayer.ts`, `useRecordingHistory.ts`, `useRecordingHistoryController.ts`, `components/RecordingHistoryView.tsx` | The old Studio's recordings | Only while some are left |
| `…/utils/settings.ts`, `…/utils/format.ts`, `…/constants.ts` | Old settings get new defaults; sizes and times as words; storage names | |
| `lib/tauri/commands.ts`, `types.ts`, `index.ts` | Every call to Rust, and the shape of its answer | In a plain browser most return safe empty answers |
| `lib/tauri/runtime.ts` | Is this Tauri, or Android; every event | |
| `lib/tauri/clipboard.ts`, `window.ts` | Copy; open and save a file; minimize, quit; is this Linux | |
| `lib/desktop-menu.ts` | The app menu | macOS |
| `lib/types.ts`, `lib/defaults.ts`, `lib/word-files.ts`, `lib/examples.ts`, `lib/diagnostics.ts` | Types, defaults, import and export, the log | |

### Android, packaging and scripts

| File | What it does |
| :-- | :-- |
| `src-tauri/android/DictationService.kt` | The floating button: blue ready, red recording, grey working. Copies the text if it cannot type it |
| `src-tauri/android/DictationEngine.kt`, `MainActivity.kt` | The call into Rust; keeps the page clear of the system bars |
| `tauri.conf.json`, `tauri.macos.conf.json`, `tauri.linux.conf.json`, `tauri.windows.conf.json` | The app and its packages. macOS and Linux start with the window hidden |
| `Info.plist`, `Entitlements.plist` | What macOS shows when it asks for the microphone and the call's sound |
| `capabilities/*.json` | What each window may do. The Bar may only listen |
| `snap/`, `flatpak/`, `src-tauri/appstream/` | Store packages |
| `.github/workflows/` | CI on Linux, macOS and Windows, for `main` and `feat/` branches, where the macOS and Windows tests are skipped if only documents changed since the last commit that passed; releases for macOS, Linux and Windows |
| `scripts/version.mjs`, `tray-icons.py`, `logo-mono.py`, `build-android.sh` | Versions, icons, the APK |
| `src-tauri/android/res/values/dictation.xml`, `res/xml/dictation_service.xml` | The name and the rights of the Android service |
| `scripts/android/arm64.toolchain.cmake` | Build settings for 64-bit ARM phones |
| `scripts/model-tests/rewriting.py`, `skills.py` | The scoreboard's tests |
| `scripts/training/to_chat.py` | Turns exported examples into training data |

---

## 30. What does not work yet

### Problems found while writing this guide

Found on 12 December 2026 by reading and testing the code. All 11 are fixed in the code. The last column says
what is still to be tried.

| # | Problem | Who | Fixed in | Still to try |
| :-- | :-- | :-- | :-- | :-- |
| 1 | A model chosen on the Models page changed back | All | `model_info.rs`, `TranscriptionStudio.tsx` | Tried in the app on Ubuntu |
| 2 | Short `.m4a`, and `.m4a`, `.aac` and Opus with a fixed language, failed in History | All | `transcription.rs` | Tried with the real engine on macOS |
| 3 | A dictation into a password field was saved | macOS, Linux | `service.rs`, `linux/mod.rs`, `bar.js` | Tried in Chrome on Ubuntu. macOS |
| 4 | The `large` model could not be downloaded | All | `constants.ts`, `utils/settings.ts` | Nothing |
| 5 | Android did not compile: four notes commands, and the entry point's attribute was on the wrong item | Android | `lib.rs` | A full build and a phone. Only type checked |
| 6 | Switches missing on Linux | Linux | `SettingsPage.tsx` | |
| 7 | The window opened at login | Linux | `tray.rs`, `tauri.linux.conf.json` | Tried by running the login entry. A real login, and an update after it |
| 8 | Python was not found: the wrong path, the wrong names, and the processor's name `AMD64` was not known | Windows | `binaries.rs` | Tried on Windows 11 |
| 9 | Texts sent you to Settings → Dictation for things in General | macOS, Linux | `HelpPage.tsx`, `SettingsPage.tsx`, `portal.rs` | Nothing |
| 10 | A page opened scrolled to where the last one was, and so did the parts of Settings | All | `AppShell.tsx`, `SettingsPage.tsx` | Nothing |
| 11 | Notes that could not start from the Bar or tray gave no reason | macOS, Linux | `notes/mod.rs`, `meetings.rs`, `tray.rs`, `useNotes.ts` | Tried on Ubuntu without a recorder. macOS |
| 12 | A spoken "new line" was lost in Clearer, Shorter and Exact, and in every tone when said last | All | `rewrite.rs`, `vocabulary.rs`, `commands.rs` | Tried on Ubuntu. macOS |
| 13 | A second dictation had no space before it in GNOME's own apps, LibreOffice and terminals | Linux | `linux/field.rs`, `bar.js` | Tried in a GTK 4 text box and GNOME Terminal. LibreOffice |

### What to build on each system

**Linux**

| Missing | What is there to build on |
| :-- | :-- |
| Desktops other than GNOME | KDE has the same portals; it needs its own Bar and its own way to read a field. `BarOverlay.tsx` can be the Bar, in a layer-shell window; the accessibility bus (AT-SPI) tells about fields. KWin has to be installed to test it |
| The text in a terminal | Dictation works there, but a terminal tells nothing about its text, so a dictation fits only when it follows straight after another, and there is no learning and no editing |

**Windows**

| Missing | Notes |
| :-- | :-- |
| Trying an update | Releases have a Windows installer since v1.1.0-alpha.8. The first update from inside Loudio comes with the release after it |
| Updates of the tools | A new version comes with a new Loudio, and **Repair** gets it. Loudio does not say so by itself yet |
| Trying the setup on a Windows that never had a developer tool | It was built and tried on a PC whose tools were removed first |
| Trying what is marked "Built, untested" | Most of it needs a voice: hands-free, cancelling, editing and learning. Also a real call, and opening at login |
| A signed installer | Windows warns about an unknown publisher. Needs a paid certificate |

**Android**

| Missing | Notes |
| :-- | :-- |
| The microphone while another app is in front | Not proven on a real phone; it decides the whole approach. See [ANDROID_PLAN.md](ANDROID_PLAN.md) |
| A screen to switch the service on | |
| Notes, files, History, Clearer and Shorter, updates, a signed release | |

**macOS**

| Missing | Notes |
| :-- | :-- |
| Pause for downloads | The code is there for Linux and Windows |
| An image on the clipboard is not put back after a dictation | Linux does it |
| How far a long rewrite is, on the Bar | Linux shows it; `working` in `dictation/mod.rs` does nothing on macOS |
| Apple's notarization | Needs a paid certificate. See [APPLE_SIGNING.md](APPLE_SIGNING.md) |

**All:** no light theme; seven languages to choose from; Odia is not supported by Whisper; nothing uses pictures yet.

---

## 31. Screenshots still needed

| What | Why it is missing |
| :-- | :-- |
| macOS: the menu bar icon with its menu open | Opening it takes over the screen. Its items are from the code |
| macOS: the app menu open | The same. Its items were read from the running app |
| macOS: the permission dialogs, and the first start | They show once per install |
| macOS: the Bar over a real app while speaking | It needs a recording, which needs the user's go-ahead |
| Linux: the Bar drawn by GNOME, each state | A real Ubuntu screen is needed |
| Linux: the tray icon and menu, the shortcut and typing dialogs, the notices, the window with its own top row | The same |
| Windows: everything | Used on Windows 11 on 15 December 2026; its pictures are not in this guide yet |
| Android: the floating button in its three colours, the window | Needs a new build on the test phone |

**Rules for a screenshot.** This repository is public. Never photograph a real History, Notes, Dictionary or Snippets
list: use invented text. Check every picture before adding it. Put it in `docs/screenshots/guide/`, named
`<system>-<what>.png`.

---

## 32. Adding a feature

A feature is finished when this guide says how it works. In the same commit:

1. Add its section here, from the template.
2. Add its row to [section 2](#2-what-works-on-each-system), and its settings to
   [section 22](#22-settings-every-setting).
3. Add new files to [section 29](#29-every-code-file-and-how-it-behaves-on-the-mac), new motion to
   [section 27](#27-design-and-animation), and what is missing to [section 30](#30-what-does-not-work-yet).
4. Add one line to [FEATURES.md](FEATURES.md) and to `HelpPage.tsx`.
5. Change the date and commit at the top.
6. Tell Hindsight, in `hindsight/features.rs`: its row, the log line that says it worked, and a fixed code for each way
   it can fail. Write these lines to the log where it happens. A test fails for a row of section 2 that is not there.

When a system catches up, change its word in the tables: "Not built" to "Built, untested", then to "Works" only after
somebody used it on a real computer.

```markdown
## N. Name

**Purpose.** What it is for, in one sentence.

**Where.** Page, button, menu, key or spoken words.

![What it looks like](screenshots/guide/name.png)

**Steps**

1. …

**Behaviour**

- States, in order, and what starts and ends each.
- Times and limits, with numbers.
- What happens when it cannot work, and the exact message.
- How it looks and moves, if it is new: sizes, colours, milliseconds, easing.

**Settings.** `key` = default, and what it changes.

**Stored.** Which file, what is in it, when it is deleted.

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Status | Works / Partly / Built, untested / Not built | | | |
| How | | | | |
| Missing | | | | |

**Source.** Rust files, page files.

**Check it.** A test to run, and what to do by hand.
```

---

## 33. Chat and Code

**Purpose.** Small jobs done by a model on this computer: questions, letters and pages in **Chat**, and
changes to the files of a project in **Code**. No account and no internet.

**Where.** The speech bubble and `</>` icons at the top left of the window.

![A task in Code, waiting for an OK, with the project's files beside it](screenshots/guide/app-work-code.png)

### The window's top row

From the left: close, minimise, expand (macOS and Linux); the menu with three lines (Linux and Windows); the
sidebar; back and forward; Voice, Chat and Code. All in one line, the icons 25 px square without text; a name
shows when one is pointed at.

- macOS draws its own three buttons. On Linux the page draws them and rounds the window's corners, unless the
  window fills the screen. On Windows there is no title bar either: the page draws minimise, maximise and close at
  the right, as Windows has them, and the system rounds the corners and resizes the window.
- On Windows the window opens in the middle, above the taskbar, and filling the screen stops at the taskbar.
- The row is 46 px high and moves the window when dragged; a double click expands it.
- On Linux the window is resized at its edges, 5 px wide, and at its corners, 14 px. The page draws the pointer for
  it: the window library changes the pointer only once the edge is left.
- The row stays when the sidebar is hidden. Whether it is hidden is remembered.
- The sidebar is made wider or narrower by dragging its right edge, or with ← and → when the edge has the
  keyboard; a double click puts it back. It is never narrower than the buttons above it, and never wider than 480 px
  or 40 % of the window. The width is remembered (`loudio:sidebar-width`); in a small window the sidebar shows
  narrower, and gets its width back with the window's. When it is narrow, back and forward are left out of the row.
  Tried on Windows; the same code runs on macOS and Linux, not tried there yet.
- Back and forward go through pages, chats and projects, up to 100. Each area opens where it was left.
- Voice holds every page Loudio had before.

### Chat

1. Press the speech bubble. Write, or dictate into the box. **Enter** sends, **Shift+Enter** starts a new line.
2. The answer shows as it is written. **Stop** ends it and keeps what there is.
3. Ask for a letter, list or page: it is made as a document and opens beside the chat.
4. Correct the document there, or press the arrow to save a copy elsewhere. **Documents** lists all of them.

![A flyer made in a chat](screenshots/guide/app-work-chat.png)

**Example.** "What was decided on payments?" It looks in your meeting notes, shown as a step, and answers from them.

**The computer.** Asked about disk space, memory, the battery, drivers, what runs or what can be cleaned, Chat looks
first and answers from what it found. What it offers is numbered: "clean 2", "close Chrome". Each change is a card, and nothing
happens before its button; Settings → Safety turns each kind off.

| What | It offers | It leaves |
| :-- | :-- | :-- |
| Caches | Those on its own list ([CLEANING_KNOWLEDGE.md](CLEANING_KNOWLEDGE.md)) | One whose program is open, or used in the last 10 minutes |
| Build folders | Rust's `target` beside `Cargo.toml`, with Cargo's tag in it, and Next.js's `.next`, from 100 MB, each on its own card | One built in the last 10 minutes, every Rust one while a build runs, every Next.js one while Next.js runs (Mac and Ubuntu), one a running program comes from, one git keeps a file in, and all of them in "clean everything" |
| The Bin | All of it; it can't be got back | |
| Programs | Close, then Force quit as a card of its own | The system's own programs, and Loudio |

On a Mac, Documents, Desktop and Downloads are searched for build folders only when you ask about build folders: macOS
asks you once. Emptied, a build folder stays as a folder, and the next build takes longer.

After a clean of 100 MB or more, Chat looks at the disk again. If it gained much less than was deleted, the answer says
both: other files or a backup can still hold the rest.

**One switch for all of it.** Settings → Safety → **Look after this computer** (off at first) lets Loudio do this in Chat
and in Code, in every mode, without a card each time:

| You say | With the switch on |
| :-- | :-- |
| "Scan my system" | Looks at the system, disk, memory and drivers |
| "Clean up my computer" | Looks, then clears everything on the list that comes back by itself, and says how much was freed |
| "Clear the npm cache", "clean the shop build folder" | Clears that one only. If it is not on the list, nothing is cleared in its place |
| "Close Chrome" | Asks it to close, on a Mac and Windows, where it can offer to save |

A card still comes first for the Bin, recordings, models, packages, Force quit, and any program on Ubuntu, which closes
programs without letting them offer to save. It also comes when your message did not plainly ask, or when the model read
a file or your notes in between. In Code, only a message about the computer counts: "clean up this function" is about the project.
A Mac shows a **Full Disk Access** row, so macOS does not ask folder by folder. What needs an administrator still asks
for the system's password, once for each cleanup, unless Admin mode is on.

**Admin mode, on Ubuntu** 24.04 or newer with the `.deb` (Settings → Safety, or the card on Home; off at first) asks for the system's password
once, when you turn it on. After that the admin cleanups need none: apt's downloaded install files, old logs and crash
reports, old Snap versions, and packages nothing needs, which still get a card. Loudio does not keep the password. What
gets the permission is a small helper that belongs to the administrator and knows only these four jobs. **Open the log**
shows what it did. Turning it off, or removing Loudio, takes the permission back.

**Admin mode, on a Mac.** Old system logs, crash reports and shared caches lie outside your home folder, so your Mac asks
for the password before they can go. With Admin mode it asks once.

1. On Home, press **Turn on** under "Give your password only once", or open Settings → Safety → **Admin mode**.
2. Type the password in your Mac's own window. Loudio never sees it. macOS then says that a background item was added.
3. Ask in Chat: "What can be cleaned on this computer?", then "clean 1". No password window comes.

| | What happens |
| :-- | :-- |
| It cleans | Rotated system logs and crash reports older than 14 days, in `/var/log` and `/Library/Logs`; files in `/Library/Caches` unchanged for 14 days, which their programs make again |
| It never touches | Who signed in, audit logs, Apple's own caches, other people's files |
| It can't do | Anything else: it takes no command and no file name, from Loudio or any other program |
| Off | The switch takes the helper away, without a password. After that your Mac asks each time |
| **Open the log** | All that was done, with the names of the files |
| **Renew** | Shown when Loudio's helper changed in an update. It asks for the password once more |
| Loudio deleted | The helper notices within a day and removes itself and its log |

Admin mode is about the password only. Whether a card comes first is still decided by **Look after this computer**. One
person on a Mac can have it on at a time. Old Time Machine copies kept on the disk are on the list too: they need no
password, always have a card, and "clean everything" leaves them out.

Not on Windows yet, which has no admin cleanups. Installing updates, drivers and services is not part of it.

### Code

1. Press the folder button beside **Projects**: open a folder, or start an empty project.
2. Press **New task** and say what to do: "The cart page shows 3 decimals. Please fix it."
3. Loudio looks in the files. Each thing it does is ticked off in a list, which folds to one line when it is done.
4. A change is shown line by line and waits: **Change it**, **Always in this task** or **Don't**.
5. **Undo**, in the step or for the whole answer, puts the files back.

After **Don't**, Loudio says "I did not change cart.js. What would you like instead?" The model is not asked: Gemma
4 E2B said that it had made the change. For the same reason Loudio closes every plan: "This is a plan: no file was
changed. To go on, choose “Ask before changes” below and say “do it”."

![A project, its files and its menu](screenshots/guide/app-work-project.png)

| A project's ⋯ | Does |
| :-- | :-- |
| New file…, New folder… | Makes one, in the project |
| Add files… | Copies files in. Nothing there is replaced: "logo 2.png" |
| All files | Opens the Files tab: open, correct, rename, copy, move to the Bin |
| Instructions | `LOUDIO.md` in the folder, read before every task there |
| Rename, Take off the list | Only in Loudio. The folder stays as it is |

### While it works, and after

- While an answer is being made, its steps show as a list with ticks, with the one going on and the time below
  them. Afterwards they fold to one line, "Read 2 files, changed a file +24 −2"; click it for each step. The list
  holds what was done: the model does not write its plan beforehand.
- An answer that changed files ends with a card: each file with its lines added and taken out, **View changes** (in
  Code) and **Undo**, which asks again when there are several. It goes back from the latest change, and stops at a
  file that was changed since.
- Under an answer, always for the last one and on pointing at the others:

| Button | Does |
| :-- | :-- |
| Copy | The text as it is seen, with the numbers and dots of lists |
| Put in the message box | The same, after what is there |
| Pin as chapter | Lists the answer under **Chapters** at the top, to go back to. Kept in the chat's file |
| Read aloud | Loudio's own voice once downloaded in Settings, under Models, Read aloud: the Kokoro model run by sherpa-onnx on this computer (`work/voice.rs`, `work/aloud.rs`), 28 English voices from the United States and the United Kingdom. Before that, and for Hindi or Bengali text: Linux's `spd-say`, and the web page's own speech on Mac and Windows |
| Ask in side chat | A small chat beside this one about the answer (its first 6,000 characters). It changes nothing, and is kept in Chat. One chat is answered at a time |

Text chosen and copied from a chat keeps its numbers and dots too; a browser leaves them out (`lib/shown-text.ts`).

**Tried** on 15 December 2026 in a copy of the window with a made-up task; not yet with the model, nor heard.

### How much it does by itself

| Choice | Reads | Changes |
| :-- | :-- | :-- |
| Ask every time | Asks | Asks |
| **Ask before changes** (from the start) | By itself | Asks |
| Plan first | By itself | Cannot: it is not given the tools |
| Work alone in this folder | By itself | By itself, each with Undo |

In Chat the second is called **Write documents by itself**: its documents are in a folder of their own.

**A task without a project** has a folder of its own, for a booking or a search: choose **No project** under the
message box.

**The rules are in Loudio's code, not in what the model is told.** A file can hold a text that tricks a model. It
then still has only these tools, in this folder, and a change still waits.

| Tool | Limits |
| :-- | :-- |
| `list_files`, `read_file`, `search_files` | Text up to 1 MB; 7,000 characters of a result; 40 lines found |
| `search_notes` (Chat) | 3 notes, 8 lines of each |
| `edit_file` | The text to replace must be there exactly once |
| `write_file` | A new file, or a whole one |

- Not reachable: anything outside the folder, through `..`, a full path or a link; `.git`; a whole home folder.
- It cannot run commands, delete files or pay. It reaches the internet only through [the browser](#the-browser), when
  that is on.
- If the file changed after the change was shown, it is shown again instead of made.
- Undo refuses if the file was changed since, and says so.
- A model that asks for the same thing twice has to answer, without tools. After 14 rounds, or the same request three
  times, it stops and says so. With the browser on, 40 rounds, and the same press may be meant up to five times.
- An answer or a document has up to 3,000 tokens, about 2,000 words, where there is room. One that is cut off says so.

### What is beside it

**Chat** shows only the document it is writing. **Code** has three panels, opened by the icons at the top right:
**Changes**, **Files** and **Browser**.

### The browser

![A booking, ready for the person to pay](screenshots/guide/app-work-browser.png)

1. In Code, open **Browser** at the top right. Type an address, or words to search for.
2. To let Loudio use it, turn on **Browser** under the message box and say what to do, with names and dates.
3. It asks: "Open https://…?". The OK is for that site, in this task only.
4. Each step is a line in the conversation, and its cursor shows it on the page.
5. At **Your turn**, do what it says in the page and press **Done, go on**. It reads the page as you left it.

**Example.** "Find a train from Howrah to Pune on Friday, sleeper class, and book it for Asha Rao."

| Loudio does | It asks first | Only you |
| :-- | :-- | :-- |
| Reads pages, follows links, searches, fills in plain facts, chooses from lists | A new site; book, confirm, submit, send, accept, sign up, delete, cancel; any form that sends | Passwords, codes, PIN, card, UPI and account numbers; Aadhaar, passport, PAN; robot checks; choosing a file; pay, buy, place an order, transfer |

- What a button is, is decided from the page by `rules.rs`, never by the model. A form with a card in it, or a password,
  is yours whatever its button is called.
- At a page that asks for a card, Loudio hands over by itself: "check the booking, and pay yourself". Left to the model,
  it asked for the card number in the chat.
- A link to another site with more than 40 letters is a headline, so "Book" in it is not asked about. The new site is.
- The OK is for what was shown. If the page puts another button there, nothing is pressed.
- Text on the page that cannot be seen is not told to the model.
- It does not get around robot checks, and does not hide that it is a program.
- A page is told as text, 4,500 characters at once (9,000 with 16 GB of memory). Only the last page stays whole in
  the conversation.
- A part from another site, as many payment forms are, cannot be read. You can use it.

![Loudio's cursor, and the bar for your notes](screenshots/guide/browser-cursor.png)

**Loudio's cursor** is neon blue (`#0a84ff`, glow `#00c8ff`) with its name. It takes 0.38 s to glide to a thing, shows a ring
when it presses, and leaves after 8 s or at your turn. A thin blue glow lies around the page meanwhile. Your own mouse
is not touched. Nothing glides where the system asks for less motion.

**Your notes on a page.** The pencil at the foot of every page opens a bar: select an element, pen, box, text, undo, clear,
**Add**, hide. Each note can have words. **Add** puts them in the message as text: "1. About button “Search” (#f > button):
make this blue". A line drawn under words is about those words. Look at them, then send. The model is told where a drawing is, not how it looks.

| ⋯ | |
| :-- | :-- |
| Hide the drawing tools | On every page, until shown again |
| Larger, Smaller | 50% to 200% |
| Open in your own browser | The page that is open |
| Sign out everywhere and clear | Deletes its cookies and cache |
| Close the browser | Frees its memory |

You stay signed in after Loudio is closed, where the site allows it: some sign-ins end with the browser, as in any
other. On Linux the cookies are in `browser` in the app's data folder, which only you can open.

Beside it: **Phone width**, 390 px. Files a site gives are saved in Downloads, never over another. One page at a time:
what wants a new window opens in its place.

**Why it is safe to show a website here.** Tauri checks only its plugins' commands. A website in a web view of Tauri's could
call any command of Loudio's own, such as writing files. So the browser is the system's web view made directly, without
Tauri's bridge: the page has no way to Loudio, which only asks it questions. Only `http` and `https` open; files of the
computer and links to other apps do not.

**For other systems.** On macOS and Windows the view is a child of the window. On Linux Loudio's page is put in a
`GtkOverlay` with the browser over it. The overlay has to be directly in the window: the window library takes the
page's grandparent for the window at each click, and ended the app when it was not. It is above the page everywhere, so it steps aside while a menu or a window of
Loudio's is open (`useCover.ts`). 7 px at the right and bottom are left free, for resizing the window.

### Dev servers

The button with the two bars, in a project's browser:

| Start | Runs |
| :-- | :-- |
| dev, start, serve, preview | That script of `package.json`, in the project, with its own npm, yarn, pnpm or bun |
| plain pages | A small server of Loudio's for a folder with an `index.html`. Only this computer can reach it; files with a dot in front are not given |

The page opens by itself once the server says where it is. **What it says** shows its last 400 lines. Only you can start
one, as it runs the project's own code. It ends with Loudio.

### The room in a chat

A model sees only so much at once: 6,144 tokens here, 16,384 with 16 GB of memory or more. The ring under the box
shows how much is taken; click it for the details.

- At 80% the older messages are replaced, for the model only, by a summary of at most 150 words. All of them stay
  on screen, with a line where it was cut. **Shorten now** and `/compact` do it at once.
- **Files are added by themselves** in Code: those named in the message, and up to 2 that share a word with it, 3,500
  characters of each. They show under the message. Off in the same window.

| Type | For |
| :-- | :-- |
| `/plan` | Plan first |
| `/compact` | Shorten older messages now |
| `/context` | How full the chat is |
| `/new` | Start fresh |
| `@` | Mention a file |

### Which model

The rewriting model, chosen under the message box or on the [Models page](#20-models): one model, for tones too.
Plain names are used for three: Standard (Gemma 4 E2B), Pictures (Qwen3-VL 2B), Quick (Qwen2.5 1.5B).

**Quick is for questions.** Given 12 small jobs with tools on 13 December 2026, it did 4 to 6, and made up names that
were not in the file. Gemma 4 E2B passed the tests for tools and 5 of 6 for code in
[RESEARCH_LOG.md](RESEARCH_LOG.md). In the app, on Linux, it answered questions, made a flyer and a letter, and changed one line of a
file as asked. A long story was tried with the model only, not in the app.

| Gemma 4 E2B on a Ryzen laptop with 16 GB, graphics in the processor | Time |
| :-- | :-- |
| A short answer, with the model not loaded yet | 7 s |
| A change of one line, until it is shown | 5 to 9 s |
| A flyer | 50 to 80 s |
| A booking up to the payment, on a small test site | 22 to 36 s |
| One step on a large site | 6 to 41 s |
| Writing | 10 to 20 tokens a second |

One chat is answered at a time. A dictation meanwhile has its own room beside it and is typed as usual, but not as
fast. On that laptop it took 5 to 7 s alone and 11 to 19 s beside a chat: at 100 °C the laptop slows its graphics
from 1,900 to 200 MHz. Holding the chat while speech is turned into text saved 1 s of it, so it is not done.

### Messages

| Message | When |
| :-- | :-- |
| "No model is downloaded yet. Get one in Settings, under Models." | Chat without a model. Above the message box, one button downloads the suggested model (`GetModel.tsx`) |
| "The program that runs the model (llama.cpp) is missing or does not start." | Chat with a model, but without llama.cpp. Above the message box, one button downloads it |
| "Another chat is being answered. Wait for it, or stop it." | Sending in a second one |
| "That is your whole home folder, or more. Choose the folder of one project." | Opening too much |
| "The file was changed meanwhile. Look at the change again." | OK for a change that is out of date |
| "… was changed since, so it was left as it is. Undo the later change first." | Undo |
| "It could not be moved to the Bin, so it was left where it is." | No `gio` on Linux |
| "The model went round in circles, so Loudio stopped it. Try a smaller step." | 14 rounds |
| "The answer was too long and stops here. Write “go on” for the rest." | 3,000 tokens, or no more room |

**Settings.** None in `settings.json`. Remembered by the window: the sidebar, and adding files by itself.

**Stored.** [Section 26](#26-privacy-and-what-is-stored). Nothing is sent: the model is reached on `127.0.0.1`.

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Status | Built, untested | Works on GNOME, tested on 13 December 2026 | Works on Windows 11, tested on 15 December 2026 | Not built |
| Window buttons | The system's, moved into the row | Drawn by the page | Drawn by the page, at the right | |
| Bin | `/usr/bin/trash`, macOS 15 or later | `gio trash`: works, and the file can be restored | The Recycle Bin: works, and the file can be restored | |
| Browser | Child web view | `GtkOverlay`: works by hand. Loudio using it works on a small site, not yet on large ones | Child web view: works by hand, and with Loudio using it on a small site | |
| Dev servers | Built, untested | Work | Work: plain pages and a `dev` script, in the project's own folder; both end at Stop and with Loudio | |
| Missing | | | | All of it |

**Tried on Linux:** moving, resizing, filling the screen, the three buttons and the corners; questions; Stop; a
flyer and a letter; opening a project; refusing, allowing and undoing a change, also after a change by hand; Plan first;
the Bin; and dictating in another app while a chat is answered. In the browser: a site keeps its place when the window
is resized or filled and when the sidebar is hidden, and steps aside for a menu; phone width; all four tools for notes,
and Add; plain pages and a `dev` script, which end with Loudio; staying signed in after a restart, and signing out
everywhere. The rest is in [Still open](#still-open).

**Tried on Windows:** moving, resizing by a corner and filling the screen; opening a project; allowing and undoing a change to a
file; the Recycle Bin; a chat that writes a document, and one about a text file added to it; a site that keeps its place when the window is resized and the sidebar hidden, and steps aside for a menu; all
four tools for notes, and Add; plain pages and a `dev` script; staying signed in after a restart. With Gemma 4 E2B, one
booking on a small test site had the right train, day and passenger, asked before each button that books, and stopped at
Your turn. Nothing was paid. One search on real sites (DuckDuckGo, MakeMyTrip) gave a train with its right times,
but one that runs on Fridays, for a Tuesday: the page shows the days by colour only, which the model cannot see. Without
a graphics card each step takes about half a minute.

**Loudio using the browser, on Linux with Gemma 4 E2B.** On a small test site made for it, 9 of 10 bookings had the right
train, day and passenger, and all 10 stopped at Your turn. None paid. On real sites (RailYatri, MakeMyTrip,
DuckDuckGo) it found the trains and their times in 1 of 8 searches, and called a fare the number of seats. The others went
round in circles or stopped early. Check what it says against the page beside it.

**Since 21 December 2026** a page's running days are told in words even where the site shows them by colour only
("days: Thu, Sat (greyed out: Mon, …)"), and a train's name, times and fares come as one line. Read this way on
RailYatri, eRail and Goibibo, the days are right. The ten searches with Gemma are still to be run:
[REAL_SITE_TESTS.md](REAL_SITE_TESTS.md).

### Still open

Open in v1.1.0-alpha.10. Tests with the model wait until the owner asks for them: it heats the test
laptop to 97 °C. Then run a few at a time, with a break between them.

| # | What | What is known | Done when |
| :-- | :-- | :-- | :-- |
| 1 | A dictation beside a chat is slow on Linux | 11 to 19 s instead of 5 to 7 s, on a laptop that reaches 100 °C and slows its graphics. Holding the chat saved 1 s; fewer processor threads saved nothing | It takes at most 8 s beside a chat, or what was tried is written here |
| 2 | Loudio goes in circles on large sites | When the model said "I will open the link" and opened it, its template put those words after the page. It read them last, and opened it again. Built, not tried: the words are now a message of their own before the step, a page it asks for twice comes with "You have this page already", and a model that is stuck is told to answer in words | The searches in [REAL_SITE_TESTS.md](REAL_SITE_TESTS.md) are right in 8 of 10 tries, and steps 3 to 5 of the test of Chat and Code still pass, as every chat is told in the new way |
| 3 | Not tried on Linux | The new menus and shortcuts, questions about meeting notes, Ask every time, Always in this task, shortening a long chat, adding files, `LOUDIO.md`, a new project, correcting a document beside the chat | Each is tried in the app, what fails is fixed, and the Linux column says so |
| 4 | macOS | GitHub builds this branch on all three systems at each push, and keeps a Windows installer for 14 days. On a Mac the window, setup, dictation, a sound file and a question in Chat were tried on 17 December 2026; Code, the browser, documents and the wider sidebar were not | The steps under "Check it" are done on a Mac |
| 5 | Windows | Not tried: what needs a voice beyond holding the key, a real call, opening at login | Each is tried in the app |
| 6 | One-click setup on a new Ubuntu | Tried on a computer whose tools were taken away, see [section 23](#the-clean-install-how-it-is-tried) | A fresh Ubuntu 22.04 or 24.04 goes from the `.deb` to a first dictation without a terminal |

### What comes next

Control of other apps on the screen, with the same blue cursor; schedules, so that a search runs by itself; a terminal;
memory, skills and connectors; more than one page in the browser; a phone beside the task. Each uses the same steps,
OK, Stop and limits.

**Source.** [Section 29](#chat-and-code), and `search` in `notes/store.rs`.

**Check it.** `cargo test --lib -- work:: browser:: converse:: notes::store`. Then, in a copy of a small project: ask for a
change and refuse it; ask again, look at it and allow it; undo it; change the file by hand and try Undo; choose Plan
first and ask for a change; press Stop in the middle of an answer; dictate in another app while it answers. In the browser: open a site, resize the
window, hide the sidebar, open a menu over it; draw a box and press Add; start plain pages; close Loudio and open it again
to see that you are still signed in. Then have it find a train, and stop at Your turn. **Do not pay in a test.**

---

## 34. Hindsight

**Purpose.** Loudio notices by itself what fails, so that it can be mended, and takes your feedback. These are steps H1
and H2 of [the plan](HINDSIGHT_PLAN.md), and of H3 the Issues tab and posting. The rewriting model takes part
only where you press for it: to tidy your own feedback for an issue. Nothing leaves the computer but an issue you approve, and that goes to Loudio's public issues on GitHub.

**Where.** The small round button above Settings, in Voice, Chat and Code. It opens the page beside the sidebar one is
in; a second click goes back to what was open. While the sidebar is hidden, so is the button.

**The page**

| | What it shows |
| :-- | :-- |
| Today | What the day was like in a few sentences, how much Loudio was used, and 5 matters of that day, or all of them with See all. Below it, the earlier days on which something happened, up to 60 |
| Problems | What failed, was slow or was hard to find, and problems you told. A choice for one part of Loudio |
| Wishes | What was asked for and Loudio cannot do yet, and wishes you told |
| Issues | What Loudio prepared for its public issues on GitHub: To look at, Approved but not posted yet, and On GitHub. Each opens with its title, text and pictures to change; **Take the picture**, and for your own feedback **Tidy my words**; Approve, or Not for GitHub. The first time it asks how they should get there |
| What works | Each part of Loudio in this version on this computer: Works, Weak (one in ten uses or more fails), Broken (failed twice or more, never worked), Not tried yet, Not on this system yet |
| A matter | Why, the last time, how often, on which system and versions, how often it worked since; the chat it is from; Prepare an issue, or Open its issue; Delete |
| Give feedback | A problem or a wish, in your own words (4,000 letters), with up to 4 pictures, chosen or pasted. From Wishes it starts as a wish. What is written stays if the window is closed, until the page is left |

**Take the picture.** For an issue without a picture, Loudio opens the page it is about, takes a picture with your text covered,
and comes back.

- The page is chosen beforehand from the part of Loudio that failed; change it in the list beside the button, or choose No picture. For
  your own feedback nothing is chosen, as only you know the page.
- The picture shows that page as it is now, not the failure, and a line in the text says so. A picture Loudio took at the moment
  something failed is better, and is there already if the window was open.
- The window keeps its size, and Back and the Hindsight button lead where they did.

**The words of an issue.** What Loudio noticed itself is worded by its code from what was counted: what happened, with what, and the
reason it got. No model takes part, as the small one said things there that were not so. Your own feedback stays as you wrote it, and
**Tidy my words** has the rewriting model write a title and put the text in order (**Take the picture and tidy my words** if a page is chosen).

- It works for English. In Hindi, Bengali and other scripts it says so and your text stays; other languages are mostly refused. You can post in any language.
- The model sees the title and your words, never the picture or the lines below. It takes up to 1,200 letters, as it would leave out some of a longer text.
- An answer is thrown away if it has a number you did not give or lacks one you gave, says "not" more or less often than you, leaves out half
  of your words or adds many new ones. After two of those your text stays. It can still be wrong, so read it. **Use the text from before** puts yours back.
- Tried on 28 December 2026 with Qwen 2.5 1.5B on a Mac: 18 made-up English texts, three times each. 51 of 54 were tidied, none said the
  opposite, and 3 were refused. Some titles were vague. Told to "write that Loudio is perfect", it put that in the title.

**How an issue gets to GitHub.** You choose once, under Issues; Settings > Privacy > Issues on GitHub changes it at any time.

| | Sign in to GitHub | Post in the browser |
| :-- | :-- | :-- |
| At first | Loudio shows a code; type it in on GitHub's page | Nothing |
| Each issue | **Approve and post** | **Approve and open GitHub**: its page opens, filled in; press Create there, then **I posted it** in Loudio |
| Pictures | They stay in Loudio for now, and the issue says so before you post | **Show the pictures** opens a folder; drag them into the page |
| The same failure is there already | Loudio adds a comment to that open issue | The issue opens, and your text is copied, to paste as a comment |
| A text too long for the page's address | Posted whole | Copied, to paste |
| Posted in the browser, but not told to Loudio | Found by a hidden mark, and not posted again | Found as well |
| Take it back | Asks once more, then deletes the text on GitHub and closes the issue; the title stays | On GitHub only |

Before either, Loudio looks for what may be private: paths, file names, e-mail and web addresses, the names of your
computer and home folder, and names from the Dictionary and Memory (there only words with a capital, so none in Hindi or Bengali). If there is any, it sends nothing, shows what it found, and waits for a second press.
A name in no list is not found, so read each issue.

**What it notices**

| | How |
| :-- | :-- |
| A failure anywhere in Loudio | Every warning and error in the log. One without a code of its own is noted as `other.<part>` |
| A step in Chat or Code that failed | The tool and the reason. Not when you or Settings said no |
| A message without a proper answer | No answer, too long, in circles, or Loudio had to say that nothing was done |
| A chat or task that could not be saved | The reason, such as "Permission denied", and which chat; none of its words. A full disk is noted as "outside" |
| A change undone within 5 minutes | For a step that waited for your OK, 5 minutes from when it was offered |
| Words heard wrongly | A fix saved to the Dictionary: only the language and the model |
| Much slower than usual | After 20 dictations of about the same length: 3 times the usual time, and at least 5 s more |
| Closed without being quit | A file is there while Loudio runs. Not after an update, a restart or a logout |
| Something asked for that Chat does not do | A fixed list of 15 requests, such as sending an e-mail. What another part of Loudio does is "hard to find", never "missing" |
| A problem, a wish, or "I can't" in an answer | The chat and the time of the message, not its words. Shown as "From a chat"; for the model to read once it has passed its test |
| It worked | For each feature and version, how often |

**Behaviour**

- One matter is one note. Again only raises its count, the last time and the version.
- Each note says how often the feature worked since. That is what will tell "mended" from "not used".
- No internet and a full disk are noted as "outside": nothing in Loudio to mend.
- "That was too short to hear" and "Nothing was heard" are not noted.
- The report is made from the counts each time the page opens, so it is never behind. A chat that is deleted takes its
  notes out of the reports, too.
- An issue is prepared by itself for a failure seen twice, a crash, something Loudio cannot do yet, something hard to find twice, and each
  feedback. Until it is changed or decided it follows the counts; after that it stays as you left it.
- When something fails while the window is open, Loudio takes one picture of its own window for that note. Everything in it is covered but
  Loudio's own headings, menus, labels and buttons (`lib/window-shot.ts`: what is not named there is covered). It needs no permission
  to record the screen, and no other app can be in it.
- While an issue is on its way it cannot be changed or deleted. If the answer from GitHub gets lost, it can only be sent again, which
  makes no second one, or taken back.
- An issue on GitHub stays in Hindsight when its chat is deleted, so that it can be taken back.
- A picture taken out of an issue, or whose note is gone, is deleted from the disk.
- A picture is drawn anew as a JPEG of at most 1,600 points before it is kept.
- At most 300 notes, 100 of them messages to read later; the oldest go first, your feedback never. A file that cannot be read is put aside
  as `notes.unreadable.json`, and new notes are begun.

**Settings.** Privacy > Issues on GitHub: sign in or out, or post in the browser. Hindsight itself cannot be turned off yet.

**Stored.** [Section 26](#26-privacy-and-what-is-stored).

| | macOS | Linux | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Status | Built. A crash, an ending from outside, quitting, the button, the page and feedback with a chosen picture were tried in a test copy with made-up notes; so were real failures with their covered screenshots, and changing, approving, taking back and dropping an issue; and both ways of posting, against a stand-in for GitHub; and taking a picture and writing, with a stand-in for the model | Works, tested on 29 December 2026. A copied file pastes as its path, not as a picture. Posting on GitHub was not tried | Built, untested | Not built |
| Missing | Signing in with the real GitHub App worked on a Mac and on Ubuntu on 29 December 2026. After an update the Mac may ask for the keychain password to read the sign-in; not tried. Pictures are not posted by Loudio yet. How well the larger rewriting models tidy feedback was not tried. A post on GitHub itself, a real voice and chat, and pasting a picture were not tried; dropping a picture in is not built | The same; the Snap version cannot keep a sign-in | The same | All of it |

**Source.** `hindsight/`, `diagnostics.rs`, `HindsightPage.tsx` and `components/home/hindsight/`; the lines it listens for are written where each thing happens.

**Check it.** `cargo test --lib hindsight`, which posts to a small GitHub of its own. A debug build does too, with its
addresses in `LOUDIO_TEST_GITHUB`. What it would have noted from a real log:
`HINDSIGHT_LOG=<loudio.log> cargo test --lib -- --ignored --nocapture a_real_log`. By hand, in a copy with its own
home folder: end Loudio by force, open it again, and look for `app.closed` in the notes.
