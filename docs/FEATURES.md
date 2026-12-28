# Loudio features

The short list of what Loudio does on `main` (December 2026, as of v1.1.0-alpha.10).
Everything runs on the computer it is installed on: no account needed, nothing uploaded unless you approve it.
Dictation audio is never kept.

**How each feature works, in detail, with pictures, animation values, code files and
what is missing on each system: [FEATURE_GUIDE.md](FEATURE_GUIDE.md).** Build from that
one.

Platform status is at the end. In short: everything below is built for macOS, and
nearly all of it for Ubuntu with GNOME and for Windows 11, where some parts are not
tried yet. Android is an early experiment
(see [ANDROID_PLAN.md](ANDROID_PLAN.md)).

## Dictation, in any app

- **Hold to talk.** Hold `fn` (or a chosen key; `Insert` is suggested on Linux), speak, let go: the words are
  typed where the cursor is, in any app.
- **Hands-free.** Press the key twice quickly to keep listening; press once more
  to finish.
- **Two dictation keys.** A second key can do the same job.
- **Any key.** One key, or up to three together, chosen by pressing them.
- **Typed the right way for the field.** A space before the text only when
  needed, a capital only at the start of a sentence, names keep their capitals.
- **Stop and carry on.** Stop halfway and dictate the rest: the two join
  into one sentence, without the full stop between them.
- **The clipboard is put back.** Loudio pastes, then restores what was on the
  clipboard. Dictations still show in clipboard history, except those typed
  into password fields, which are not saved in History either.
- **Paste the last dictation again** from the Bar or the menu bar.
- **Never types over silence.** A pause, a hum or a cough types nothing.
  Whisper's habit of inventing "Thank you." over silence is caught.
- **Repeats removed.** Word loops ("the the the the") and a sentence repeated
  twice are cut; a short word like "very very" is kept.
- **Languages.** Choose the languages you speak; with Auto Detect, each phrase
  between pauses keeps its own language, and a phrase detected wrongly is
  transcribed again in the right one.

## The Bar

- A thin line at the bottom of the screen that never takes the keyboard from
  the app you are typing in.
- Shows listening levels, "Working…", and the result.
- Pointed at, it opens to a microphone button, Take notes, and Paste last
  dictation.
- Shows tips about features you have not used yet; tips can be switched off.
- Offers to take notes when a call app (Zoom, Meet, Teams, FaceTime and others)
  starts using the microphone.
- Only the part of the Bar that is showing takes the mouse; everything around
  it still reaches the app below.

## Tone

- **Exact** (as said), **Light** (no "um" or repeats), **Clearer** (reworded to
  read well) and **Shorter** (fewer words). Every tone adds punctuation.
- Compare all four on your own last dictation on the Tone page.
- Every rewrite is checked against what you said: if the rewriting model drops
  or invents meaning, your own words are typed instead.
- A long dictation is rewritten in parts, divided where a thought ends, and on
  Linux the Bar says how far it is. After a minute the rest is typed as it was said.

## Editing by voice

Select text, hold the dictation key and say what to do with it:

- "Make this shorter", "make it more formal", "fix the grammar",
  "proofread this", "rephrase this", "turn this into bullets",
  "translate this to Hindi", or "Loudio, …" with any instruction.
- **"Fix spelling"** fixes, without the rewriting model, the mistakes Loudio
  has learned and words one letter off a name in your Dictionary. It never
  changes a real English word. When there is nothing learned to fix, the
  rewriting model fixes ordinary spelling mistakes.
- **"Fix Mir"** (any word in your Dictionary) fixes only that word.

## Punctuation and layout by voice

- "comma", "full stop", "period", "colon", "question mark",
  "exclamation mark", "semicolon", "open quote" … "close quote",
  "open bracket" … "close bracket".
- "new line" and "new paragraph", when said on their own.

## Dictionary and learning

- Add names and words spelled your way, or what they are often misheard as.
- **Learns from your fixes.** Correct a misheard word right after dictating:
  the Bar shows "Learning your fix…", then a card with what was learned, the
  whole dictation with the fix marked, and any copies or near-spellings of the
  same mistake still in it. **Fix it** fixes those in place (one Undo takes it
  back).
- A plain word needs the same fix twice before it is used ("Noted"); a name or
  term is learned at once. Rewordings are never learned.
- Learned words are given to the speech model as hints, so they come out right
  next time.

## Snippets

- Say a short phrase, get saved text: an email address, a signature, a link.
- "My work email address" also works for the trigger "my work email".
- A spoken snippet is typed exactly, never rewritten by a tone.

## Notes for calls and meetings

- Records you and the others on the call (system audio), then writes it down.
- Skips typing, breathing and other noise with a voice detector (Silero VAD), so
  the speech model does not make up lines over it.
- Labels the speakers after the note ends (pyannote and 3D-Speaker models, run
  by sherpa-onnx).
- Adds a summary, decisions and action items, checked against what was said.
- Offered on the Bar when a call starts; stops with the call.
- Makes a note from an audio or video file recorded elsewhere, such as a phone's
  voice memo or a saved call.
- Keeps each meeting's recording, with a player, until you delete it.
- Wrong number of speakers? Say how many people spoke and the lines are labelled
  again from the recording.
- Correct any line of the transcript, by typing or by voice: dictate at the
  cursor, or select words and say them again or say what to change. Loudio
  learns the fix, adds it to the Dictionary, and offers to change the same
  mistake in the rest of the note.
- Puts names in notes of Google Meet calls, with a Chrome extension that sends
  who is there and who is speaking to Loudio on the same computer. The note
  lists who joined, how long each spoke and who stayed silent.
- Select several notes to delete them at once.

## Chat and Code

- The window has its own top row on macOS and Linux: the close, minimise and
  expand buttons at the left, then the sidebar, back, forward, and small icons
  for Voice, Chat and Code.
- **Chat** with a model on this computer, without the internet. It writes
  documents and pages, shown beside the chat, and can look in your notes.
- **Code:** tasks in the folders you open, and no others. It reads, searches and
  changes files; each change is shown and waits for your OK, and can be undone.
- Choose how much it does by itself: ask every time, ask before changes, plan
  first, or work alone in the folder.
- Files: make, rename, copy, correct, add, and move to the Bin.
- **Browser** beside a task, with its own cookies. Loudio finds and fills in with
  its own blue cursor; it asks before each new site and before anything is sent.
  Signing in, codes, cards, robot checks and paying are always the person's.
- On any page: point at things, draw, box and write, and add the notes to the
  message. Phone width, zoom, and saving files to Downloads.
- Dev servers: starts a project's own from its scripts, or shows plain pages.
- The Mac's menu bar has Loudio, File, Edit, View, Go, Developer, Window, Help;
  the same shortcuts work on Linux.
- Ticks off its steps while it works, and lists the files an answer changed with
  one Undo for all of them.
- An answer can be copied with its numbers and dots, put in the message box, pinned
  as a chapter, read aloud, or asked about in a side chat.
- On Linux, a menu button holds the menus a Mac has at the top of the screen.
- Adds the files a message is about, and shortens older messages when the chat
  is nearly full. `/` for commands, `@` for files, and a Stop button.

## History

- Every dictation, as text only; audio is never kept.
- Transcribe an audio file from the History page. For video, or a recording with
  several speakers, import it in Notes.
- Copy, select several, delete. The newest 2,000 are kept.

## Training examples

- Off by default (Settings, Privacy). While on, each dictation of 4 to 400
  words is kept as text: what was heard beside what Loudio wrote, with the tone
  and the model. Never audio, notes, transcribed files, snippets or the text
  around the cursor.
- A review page to fix, approve, delete and export them. Only approved ones are
  exported, as JSON Lines, for `docs/TRAINING_GUIDE.md`.

## Models

- One speech model (Whisper, through whisper.cpp) and one rewriting model
  (through llama.cpp) are used at a time.
- The Models page lists every model Loudio can run, as tables: 10 Whisper
  models (including English-only and compressed large-v3-turbo) and 8
  rewriting models, 4 of which also read pictures (Gemma 4 E2B, Qwen3-VL 2B
  and 4B, VisionPsy2 850M).
- A scoreboard shows how each rewriting model did in the same tests: rewriting,
  code, automations, reasoning, memory and pictures.
- For each: size, memory needed, whether it fits this computer, and, on click,
  parameters, languages, licence, its Hugging Face page and where it is stored.
- One of each kind is suggested from this computer's memory.
- Use this, Download, Download again and Delete. Downloads resume after a lost
  connection and are only used once their size matches exactly.

## Settings

- **General:** the microphone for notes, languages and Auto Detect, copying results,
  the call offer, editing by voice, tips, dictation keys, the access Loudio needs.
- **Dictation:** dictation on or off, the Bar, punctuation by the model, and the
  Bar's extension on GNOME.
- **Speech:** runtime, speech model, translation, and advanced engine options.
- **Privacy:** learning from corrections, whether dictation history is kept, and
  training examples.
- **Hindsight:** Loudio notes what fails, what is slow and what it is asked for and lacks, without what you dictate or
  write in a chat. Its page, from the round button above Settings, shows each day, the problems, the wishes and what
  works, and takes your feedback with pictures. Under Issues it prepares what could be told on GitHub, with pictures of its
  own window in which your text is covered, for you to change and approve; one button takes a missing picture, and another has the rewriting model tidy your own feedback, in English. An approved one is posted by Loudio, signed in as you, or on GitHub's own page in your browser. Nothing leaves this computer without your OK.
- **System:** start at login (hidden in the menu bar or tray), stay running, updates,
  tools, per operating system.
- **About:** the app and who made it.
- **One-click setup** on macOS, Ubuntu and Windows: one button gets what is missing and
  turns dictation on. No Homebrew, apt, snap, Python or administrator rights needed. Nothing
  is downloaded before you press it.
- **System Readiness:** checks FFmpeg, whisper.cpp, the speech model and OpenAI Whisper, and
  shows where each is. Help lists where every file is on disk.

## Help

- What each feature does, with a drawing of each.
- Every voice command, the words Loudio uses, the steps a dictation goes
  through, and where Loudio keeps things.

## Updates and installing

- Updates itself (signed with Loudio's updater key); stable and beta installs
  have separate update feeds, so a test build never reaches stable users.
- macOS: signed with Loudio's own certificate, so permissions survive updates.
- Opens at login on macOS (hidden in the menu bar) and Linux (hidden in the tray).
- Model downloads resume after a lost connection; on Linux and Windows they can be
  paused.

## Platform status

Everything above is built for macOS, and Linux has it on GNOME. Learning from fixes
and editing by voice work there in apps that tell the desktop about their text, as
GTK apps, Chrome and Electron apps do. Terminals do not: there the words are typed, and one dictation carries on from the last. Windows has nearly all of it; the table says what was tried.

| | macOS (Apple Silicon) | Linux (Ubuntu, GNOME) | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Builds | Yes | Yes (.deb, snap) | Yes (installer, alpha) | Debug APK only |
| App window, History, file transcription | Works | Works | Works on Windows 11 | Last built with an older screen |
| Dictation in any app, the Bar, learning from fixes, editing by voice | Works | Works on GNOME 50 (Wayland). In terminals, dictation only | Dictation and the Bar work; learning and editing by voice are built, untested | Floating button, experimental |
| Notes for calls | Works | Built, untested | Works; a real call is untested | Not built |
| Call offer | Works | Works on GNOME | Built, untested | Not built |
| Updates | Works | Works | Works | Not built |

The full table, and what to build on each system, is in
[FEATURE_GUIDE.md](FEATURE_GUIDE.md#2-what-works-on-each-system).

The order is: macOS (done), Linux (done on GNOME), then Windows (in alpha), then back to
Android.
