# Changelog

All notable changes to Loudio are recorded here. Each released version has a
heading containing its tag in square brackets — the release pipeline refuses to
publish a tag with no matching section.

## [Unreleased]

### 🚀 Highlights & Features
- Hindsight prepares issues: a new tab, Issues, lists what Loudio would tell on its GitHub page, ready to read. When
  something fails, Loudio takes a picture of its own window by itself and covers your text in it. Change the title and
  text, add or remove pictures, then approve it or not. If there is no picture,
  one button opens the page it is about and takes it. What Loudio noticed itself it words from what it counted; your own
  feedback in English can be tidied by the rewriting model, for you to check.
- Approved issues can be posted, in the way you choose: GitHub's own page opens in the browser, filled in, or Loudio
  posts them after you sign in to GitHub. Loudio asks once and remembers; change it in Settings, Privacy. Before anything goes
  out, it looks for names, files and addresses that may be private. What Loudio posted can be taken back.
- Hindsight has a page: a small round button above Settings, in Voice, Chat and Code. It shows what each day was like,
  the problems, the wishes, and what works in this version on this computer. Give feedback takes a problem or a wish in
  your own words, with up to four pictures. Everything can be deleted there, and nothing leaves the computer but an issue you approve.
- Hindsight, its first step: Loudio notices by itself what fails in Voice, Chat and Code, what is much slower than
  usual on this computer, and what it is asked for and cannot do. It keeps one note for each matter and counts how
  often it happens. Nothing you dictate or write in a chat is in the notes, and nothing leaves the computer by itself.
- The hidden sidebar opens over the page while the pointer is on its button or on it, in Voice, Chat and Code,
  and hides again once the pointer leaves. A click on the button still keeps it open.
- Going from Voice to Chat or Code makes the window fill the screen, not full screen. After that the size
  changes only with the window's own buttons. On a Mac the green button now fills the screen and puts the window
  back, too; full screen is in the View menu.
- One switch, "Look after this computer" in Settings, under Safety: Loudio then looks, clears caches, old logs and
  build folders, and closes programs when you ask, without a card each time, in Chat and in Code. The Bin, recordings,
  models, packages and Force quit still ask first. Off until you turn it on.
- Admin mode, on a Mac and on Ubuntu 24.04 or newer: your system asks for your password once, and Loudio then does
  the admin cleanups without it, when you ask. Loudio never sees the password. A small helper with a short fixed list
  of cleanups gets the permission, never Loudio itself, and it writes down all it does. A card on Home offers it once;
  the switch and the log are in Settings, under Safety. Off, or with Loudio removed, the permission is gone.
- On a Mac, Chat also offers old system logs, crash reports, shared caches and old Time Machine copies on this disk.
- Ask about drivers: which are in use, their versions, and what other makers added. "Scan my system" looks at the
  system, disk, memory and drivers together.
- Delete all chats, or all Code tasks, at once: from the three dots beside the sidebar's search, or in
  Settings, Privacy. One window asks first; a chat being answered stays. Every delete window works from
  the keyboard on Mac, Ubuntu and Windows: Cancel is chosen first, the arrow keys move between the two,
  Enter does the one chosen, Delete (⌫ on a Mac) deletes and Esc cancels.
- Point at a chat or task in the sidebar and press Delete (⌫ on a Mac) to open its delete window; press it
  again to delete.
- Chat can clean what needs an administrator. On Ubuntu: downloaded install files, logs older
  than 14 days and crash reports, old Snap versions, and packages nothing needs. A card shows it, then the
  system asks for the password in its own window; Loudio never sees it. "Run it yourself" shows the commands.
- Settings has a Safety section: a switch for each thing Chat may do on the computer, and the rules that
  always hold. A card says so once, before the first chat.
- Every chat and task in the sidebar has three dots, to rename or delete it without opening it.
- Chat can let a model think before it answers: Off, Low (the start), Medium or High, in the model menu,
  for models that can think (Gemma 4 E2B). A "Thinking…" line shows while it thinks, then "Thought for
  12 s", which opens to read its thoughts. Dictation never thinks, so it stays instant.
- Cleaning Google Chrome now covers every profile: its caches, GPU and shader caches, downloaded
  components and crash reports, on Mac, Ubuntu and Windows. Sign-ins, passwords, cookies, history,
  bookmarks and the data sites keep offline are never touched, and nothing is cleaned while Chrome is open.
- The model menu in Chat shows the real model names, such as Gemma 4 E2B and Qwen2.5 1.5B.
- Answers are read aloud in Loudio's own voice, made on this computer: 28 English voices,
  American and British, women and men, each with Listen and Use. A one-time 395 MB
  download (the sherpa-onnx engine and the Kokoro model). Until then, and for Hindi or
  Bengali text, the system's voice reads as before.
- Models moved into Settings, with a tab for each kind: Speech to text, Rewriting, Read
  aloud, Scores and Other models.
- Tabs sit together in one bar, the selected one in blue.
- Settings opens nearly as large as the window.
- Chat can look at the computer, and explain what it finds: disk space, memory, battery,
  the programs using the most memory and processor, the system, and Loudio's own files.
  It only looks; it changes nothing.
- Chat remembers short notes about you, in one file on this computer. It keeps new ones by
  itself and asks before it changes one; each can be undone. See, change, delete, import and export the notes in
  Settings, under Memory, and turn off "Learn from chats" there. Notes never reach a website.
- Chat can free space in Loudio's own files: models not in use, older engine builds,
  half-finished downloads and the recordings of notes older than 90 days. The card says what is
  deleted for good before you allow it; recordings are kept 30 days and come back with Undo, and
  the notes' text always stays. "Undo all" under an answer now covers notes and recordings too.
- Asked about the computer's storage, memory, battery, programs or system, Chat looks first by
  itself, so even a small model answers from what is really there. Asked what takes the disk
  space, it now tells the biggest folders in the home folder and the biggest apps installed.
- Loudio warns before the memory or the disk runs out: once on the desktop, and on Home until it
  is fixed, with "Open in Chat" to see what takes it and "Free Loudio's model" to give its memory
  back. Its own code looks twice a minute; no model runs for it.
- Chat can close a program you name, after you allow it. It is asked to close as when you close
  its window, so it can ask to save; if it is still open 10 seconds later, a separate Force quit
  card says that unsaved work is lost. The desktop's and the system's own programs, other
  people's programs and Loudio are never offered.
- Small models handle Chat better. Plain requests such as "how much space is free?", "what did
  we decide in the meeting?", "clean 1 and 2", "empty the bin" and "remember that…" are done by
  Loudio itself, each change still waiting for your OK. A chat is offered only the tools it can
  use now, a model that picks tools poorly is offered none unless you ask for a document, and an
  answer that claims something was done when nothing ran is asked again. With Qwen 2.5 1.5B this
  took Loudio's test from 11 to 24 right answers of 26.
- Chat can clean the computer's caches and empty the Bin, after you allow it: picture previews,
  browser caches while that browser is closed, VS Code's caches, package download caches, and on
  the Mac old app logs and on Windows old temporary files. Only folders on Loudio's own list are
  offered; the card says everything is deleted for good, and that the Bin can't be got back.
- Chat can clean the build folders of projects, which are often the biggest thing on a developer's disk:
  Rust's `target` and Next.js's `.next`, each on its own card that says the next build takes longer. Only
  folders that their tool marks as made again are offered, never while a build or a program from them runs,
  and never as part of "clean everything". On the Mac, Documents, Desktop and Downloads are searched only
  when you ask about build folders, as macOS asks once.
- Chat is more careful with build folders: one that git keeps a file in is left, and so is Next.js's `.next` while Next.js
  runs (on Mac and Ubuntu). After a larger clean it looks at the disk again, and says so when the disk gained much less than was deleted.
- Every menu can be used from the keyboard: Enter opens it and moves into it, so a second Enter chooses.
  Before, the keyboard stayed on the button, and the second Enter closed the menu again.
- A short question about the Bin is answered by Loudio from what it sees: how much is in it, or that macOS
  keeps it hidden, and that it can be emptied. A small model had said it can't be cleaned.
- Chat no longer gives the Bin a size it made up, where Loudio cannot see how much is in it.
- On the Mac, a warning's desktop notice comes from Loudio, with its name and icon. It came from Script
  Editor, and a click opened that. macOS asks once whether Loudio may show notices.
- A card that waits for you is always shown whole, even after a long answer or when you had scrolled up.
  It could stop half under the message box, its buttons out of reach.
- A question such as "What can be cleaned?" that names something on the list no longer puts up a card to clean it.
- More can be cleaned: the download caches of uv, Rust and Gradle on every system, and on the Mac those
  of Go, Deno and CocoaPods, Xcode's build files, and updates that apps downloaded and already installed.

### 🐛 Fixed Bugs & Issues
- On a Mac, the window's close, minimise and expand buttons are level with the icons beside them. They sat a little
  too low. On macOS 26 and later they now also have the system's own, larger size.
- "Close TextEdit" shows its card at once, however little memory the program uses. Before, Chat could
  close only the biggest programs, and only after listing them.
- On the Mac, a program and its helpers are one: Chrome and Claude no longer show up several times, and
  Apple's own apps, such as TextEdit, can be closed too.
- On the Mac, asking about disk space no longer makes the system ask for your Documents, Desktop,
  Downloads, music, cloud drives and other apps' data. Chat leaves those folders out, and says so.
- A look at the disk always ends in time. A folder that never answered, such as one of a network drive
  that is gone, kept Chat waiting for good.
- Chat no longer says it closed a program that had already ended, and a question such as "What system
  is this?" after closing one no longer brings the card back.
- "What system is this?" is answered from the computer, not made up.
- With "Ask every time", a question about the computer or your notes shows the card for the look. A small
  model had answered without looking.
- With "Learn from chats" off, "remember that…" is answered by Loudio itself: it was not kept, and why.
  A small model had said that it remembers. A question about yourself no longer offers to change a note.
- "Remember that I like jazz" is kept. Beside a note about tea it had offered to reword that one instead.
- On the Mac, a program's memory is what Activity Monitor gives. A full Mac moves memory out of sight, and
  Chat had said 197 MB for a Chrome that held 5.5 GB.
- After a crash on the Mac, the model Loudio had loaded no longer stays in memory once it is used again.
- Cleaning old logs (Mac) and old temporary files (Windows) takes only the old files. Empty folders of
  apps had gone too.
- One very large cache no longer uses up the counting time of the others.
- Loudio's browser tells the model which days a train runs where a site shows them by colour only, and
  keeps each train's name, times and fares on one line.
- Chat's memory works in ordinary talk. Say something lasting about yourself, such as "I'm vegetarian,
  what can I cook?", and Loudio remembers it by itself and shows it under the answer, with Undo. It asks
  only before it changes a note you have, such as a new home, or forgets one. Before, only a message
  that began with "Remember" was ever kept.
- Chat explains how its memory works when asked, and answers what a place is like in a month instead of
  refusing it as live weather.
- Chat keeps to what it remembers, such as what you eat and how short you like answers, and "What do
  you know about me?" tells all of it.
- After a Clean, Close or Remember card, Loudio writes the answer itself, so Chat can no longer
  say the opposite of what happened.
- Chrome's caches are no longer left alone while an Electron app such as Slack or VS Code is open.
- When Chat names what can be cleaned but leaves out Loudio's numbers, Loudio adds its own numbered
  list under the answer, so you can say "clean 3".
- "Yes, please clean that" now shows the card for the one thing Chat offered, and Chat can no
  longer keep saying it cleaned something when nothing was cleaned.
- Loudio's own voice left out every word its word lists lack: numbers, sizes like GB, names
  such as Loudio and program names. Numbers and short forms are now read as words, and other
  words are said from the words they are made of.
- The name of a button under an answer shows above it, where the chat's edge no longer cuts
  it off.
- The rewriting model is freed after 10 minutes unused, giving back about 1.3 GB of
  memory. A dictation started after that loads it again while you speak, and waits up
  to 8 seconds for it.
- On Ubuntu the window's corners stay round while Settings is open.

## [v1.1.0-alpha.10] - 2026-12-19

An alpha for developers and testers: meeting notes you can listen to and keep. Built
and tested automatically on macOS, Ubuntu and Windows; the new buttons were not tried
in the app by hand yet.

### 🚀 Highlights & Features
- A note's recording can be saved to Downloads, named after the note: with both voices
  in both ears, or split, your voice on the left and the call on the right.
- **Write the summary again** is there on every finished note, not only after a
  correction.

### 🐛 Fixed Bugs & Issues
- A note's recording plays with both voices in both ears. It kept yours on the left
  and the call on the right, which is still how the file is kept for telling speakers
  apart.
- A number typed after a dictated word, such as "Clothing" made "Clothing668", is no
  longer learned as a fix in the Dictionary.

## [v1.1.0-alpha.9] - 2026-12-18

An alpha for developers and testers: one click now sets up Loudio on a Mac and on
Ubuntu too, as on Windows. Both were tried with a clean install, on macOS 27.2.1 and
on Ubuntu 26.04.1 with GNOME 50.

### 🚀 Highlights & Features
- **One click sets up Loudio on a Mac.** whisper.cpp and FFmpeg are now inside Loudio,
  so the one button downloads only a speech model, turns dictation on and opens Home.
  No Homebrew needed. Tools you installed yourself are still used first.
- **One click sets up Loudio on Ubuntu.** The `.deb` carries whisper.cpp, with its part for
  the graphics card, and FFmpeg. No apt, snap or terminal needed.
- Nothing is downloaded at the first start any more before you press a button.
- On macOS, Chat and the rewriting tones get llama.cpp by themselves (17 MB), without
  Homebrew.
- OpenAI Whisper brings its own Python where the computer has none that can be used, and
  shows how far its install is, in percent.
- Home says what is left to allow when dictation is on but may not hear you or type yet.

### 🐛 Fixed Bugs & Issues
- On a new Mac, Loudio no longer makes macOS ask to install Apple's developer tools.
- The first dictation on a new Mac no longer waits about 10 s for the graphics.
- On macOS 27, Loudio notices that you allowed the microphone and the keyboard, and
  starts again by itself to use them. Before, it said "Not allowed yet" until you
  opened it again by hand.
- **Allow access** opens the list in System Settings that Loudio is in.
- The Mac's disk image opens without a licence to agree to.
- Chat with a model but without llama.cpp says what is missing, with a button to get it.
- On a new Ubuntu nothing could be downloaded, because it has no `curl`. The package now
  asks for it.
- On Linux the desktop asks for the key first and for typing after that, not both at once,
  and a no is kept. Home says what to switch on.
- The Bar on GNOME comes back when you install it again after switching it off.
- On Linux, OpenAI Whisper no longer brings 4 GB for NVIDIA cards that are not there.
- The log says which whisper-cli heard each dictation: Loudio's own, the snap, or an
  installed one.

## [v1.1.0-alpha.8] - 2026-12-16

An alpha for developers and testers: the first Loudio for Windows, set up with one
click. Tried on one PC with Windows 11; the macOS and Linux builds pass their
automatic tests, but the new parts were not tried there by hand.

### 🚀 Highlights & Features
- **Loudio for Windows.** Dictation in any app, the Bar, notes with the microphone and
  the computer's sound, speaker labels, summaries, Chat, Code and the Models page.
- **One click sets it up (Windows).** The setup file asks nothing and opens Loudio. One
  button downloads whisper.cpp, FFmpeg and a speech model into Loudio's own folder,
  turns dictation on and opens Home. No Node.js, Python or administrator rights needed.
- On Windows, System Readiness has Repair, which gets the tools again. Uninstalling
  removes the tools and models; notes, History and settings stay unless you say so.
- Any key can be the dictation key, alone or up to three together: Settings → General →
  Add a shortcut key.
- A long dictation is given longer, and one that was given up on is kept in History.
- The sidebar can be dragged wider or narrower, and Windows has the same top row as
  macOS and Linux.
- Chat has one button that gets the suggested model.
- Releases have a Windows installer, and Loudio on Windows updates itself.

### 🐛 Fixed Bugs & Issues
- Settings and History are read at once when Loudio opens; a setting changed in the
  first seconds is no longer lost.
- Choosing another rewriting model while one loads no longer ends in a timeout.
- On Windows, helpers end with Loudio, however it ends.
- Two fingers past the end of a page no longer move the whole app.

## [v1.1.0-alpha.7] - 2026-12-15

An alpha for developers and testers: Chat and Code show their work, a menu and
smoother movement on Linux. The new parts were tried with sample data only.

### 🚀 Highlights & Features
- On Linux, a menu button at the top left of the window holds File, Edit, View, Go,
  Developer, Window and Help, with Settings, About and Quit below them.
- The icons in the window's top row are lighter, and Code has a new one.
- **Chat and Code show their work.** Steps are ticked off in a list while Loudio
  works and fold to one line after. A card lists the files an answer changed, with
  one Undo for all of them.
- Under each answer: copy it, put it in the message box, pin it as a chapter, have
  it read aloud, or ask about it in a side chat.
- On Linux, Settings offers a one-click fix when Print Screen does nothing while fn
  is held to dictate.
- Menus, small windows, side panels and the change between Voice, Chat and Code fade
  in softly.

### 🐛 Fixed Bugs & Issues
- On Ubuntu, a tap on the dock while the dictation key is held opens the app.
  Before, nothing came forward, or only an "is ready" notice did.
- Text copied from a chat keeps the numbers and dots of its lists.
- On Linux, the cursor is level with the text in the message box, and names with
  their icons.
- On Linux, Settings, Chat and other pages no longer stall the first time they open,
  and a long History opens without a hitch.
- The compressed large-v3-turbo speech model can be downloaded, chosen and deleted.

## [v1.1.0-alpha.6] - 2026-12-14

An alpha for developers and testers: Chat and Code with a model on this computer,
and a browser beside a task. Tried on Ubuntu; the macOS build passes its automatic
tests, but nobody has used the new parts there yet.

### 🚀 Highlights & Features
- **Chat and Code, with a model on this computer.** Ask questions, have letters
  and pages written, and have small changes made in the folders you open. Each
  change to a project is shown first, waits for your OK, and can be undone.
- The window has its own top row: its buttons at the left on macOS and Linux,
  the sidebar, back, forward, and icons for Voice, Chat and Code.
- **A browser beside a task in Code**, for bookings and for pages you make.
  Loudio uses it with a blue cursor of its own, asks before each new site and
  before anything is sent, and leaves signing in, codes and paying to you.
- Point, draw and write on a page, and add the notes to your message. Start a
  project's dev server from the same place.
- The Mac's menu bar has File, Edit, View, Go, Developer, Window and Help.
- At a page that asks for a card, Loudio stops and hands over to you by itself.

### 🐛 Fixed Bugs & Issues
- Loudio no longer asks huggingface.co about the speech model before every
  dictation. On a slow connection that took seconds. It also looks for the speech
  engine once, not each time.

### ⚠️ Known Issues
- On large booking sites Loudio often goes in circles or stops early: it found the
  trains in 1 of 8 searches. A fix is in this version but was not tried yet.
- On Linux, a dictation while a chat is answering took 11 to 19 seconds instead of
  5 to 7 on the test laptop.

## [v1.1.0-alpha.5] - 2026-12-13

An alpha for developers and testers: correct a note's transcript by voice, the
same dictation keys and Bar on Linux as on macOS, and fixes for lost words.

### 🚀 Highlights & Features
- **Correct a note's transcript (by voice on macOS and Linux).**
  Double-click a line, then type, dictate at the cursor, or select words and say
  them again or say what to change. Loudio learns the fix and offers to change
  the same mistake in the rest of the note.
- Linux has a second dictation key, and Settings calls both what macOS does: Key
  to hold and Second key. A laptop's fn is shown as fn, not WakeUp.
- The Bar on GNOME moves and looks as on macOS: the same timing, curves, sizes
  and icons. Press Update for its extension in Settings.

### 🐛 Fixed Bugs & Issues
- Words are no longer lost to the Dictionary. The small speech model sometimes
  wrote one Dictionary entry in place of a long stretch of speech; that stretch
  is now heard again without the Dictionary. It covers dictation, notes and files.
- A changed day, month, time or number is no longer learned as a misheard word.
- On Linux you can switch apps while holding the key. Let go during Alt+Tab, in
  the overview or with Ctrl down, Loudio never heard it and kept listening.
- The key also works in GNOME's overview and menus.
- Hands-free no longer ends at once when the second tap is held a little long.
- Locking the screen on Linux no longer stops Loudio from typing. GNOME ends the
  connection then; the next dictation sets it up again and is typed.
- Words dictated into the middle of a sentence no longer start a new one ("at
  ten. With all the managers in the big room").

## [v1.1.0-alpha.4] - 2026-12-13

An alpha for developers and testers: dictation into any app and the Bar come to
Linux, and notes gain imported recordings, people's names and better speaker
labels.

### 🚀 Highlights & Features
- **Dictation into other apps on Linux.** Hold a shortcut (Insert by default),
  speak and let go; the text is pasted where the cursor is, terminals included.
  Escape cancels, and the old clipboard comes back afterwards.
- **The Bar on Linux (GNOME).** A small GNOME Shell extension, installed from
  Settings, draws the same Bar as on macOS.
- **Linux learns from fixes and edits by voice**, as macOS does, and offers to
  take notes when a call starts.
- **A dictation goes on with the last one's sentence (macOS, Linux).** Stop after
  "The meeting is on Monday", add "because the office is closed", and the full
  stop and capital between them go.
- **Import a recording** on the Notes page: an audio or video file becomes a note
  with a transcript, speakers and a summary.
- **People's names from Google Meet calls**, through a Chrome extension that only
  talks to Loudio on the same computer.
- **Say how many people spoke** in a note, and its lines are labelled again.
- **Models page:** Download is its own button with Cancel and Remove download,
  each model says what it understands, and a scoreboard shows how the rewriting
  models did. Gemma 4 E2B is new, and suggested from 12 GB of memory.
- **Training examples**, off by default: keep dictations to fix, approve and
  export for training a model.
- The Dictionary and the Snippets can be imported and exported.
- On Linux the window buttons follow the desktop theme and the menu bar is gone.

### 🐛 Fixed Bugs & Issues
- A note's recording plays on Linux, where the player only showed "Error".
- Notes find the pauses over a fan or hum, so text no longer comes up to 28 s
  late, and a note's length no longer counts the time spent writing it.
- Notes no longer gain made-up lines such as "Thanks for watching" over typing
  and breathing.
- Notes on Linux record on PipeWire systems where no sound arrived before.
- A spoken "new line" is kept in every tone, and long dictations are rewritten.
- Clearer and Shorter work with Gemma, and the rewrite engine needs about half
  the memory for it.
- A note deleted while its summary was being written stays deleted, and an update
  no longer restarts Loudio while a note is being taken.
- A model chosen on the Models page stays chosen. Changing any setting
  afterwards used to bring the old one back.
- Transcribe a file reads `.m4a`, `.aac` and Opus recordings of any length, in
  any language setting.
- A dictation into a password field is no longer saved in History or as a
  training example, and the model no longer rewords it. On Linux it also stays
  out of clipboard history; press Update for the Bar's extension first.
- The largest speech model can be chosen in Settings again: `large-v3` replaces
  `large`, which could no longer be downloaded.
- Opened at login on Linux, Loudio waits in the tray, as it does on macOS.
- When notes cannot start from the Bar or the tray, Loudio says why.
- A page opens at its top, not where the last one was scrolled to.
- Help and messages name the right part of Settings for the dictation key.
- Windows: the Python engine is looked for where Windows keeps it.
- Android: the app compiles again.

## [v1.1.0-alpha.3] - 2026-12-12

An alpha for developers and testers: faster, resumable model downloads, a tidier
Linux tray, and fixes to notes and the dictionary.

### 🚀 Highlights & Features
- **Faster model downloads with Pause and Resume (Linux, Windows).** A model
  downloads over several connections at once, and Pause keeps what has arrived,
  also after Loudio quits, so Resume carries on from there.
- **Meeting recordings are kept until you delete them.** Both sides are saved
  beside the note (your voice left, the call right, about 22 MB an hour), so a
  meeting can be transcribed again or its speakers relabelled. The note shows a
  player and Delete recording.

### 🐛 Fixed Bugs & Issues
- File > Quit and Ctrl+Q now quit Loudio on Linux instead of hiding it in the
  tray.
- Linux shows one tray icon, not two, and its menu shows its rows instead of
  coming up empty.
- Notes keep recording the call when the audio device changes, such as
  connecting Bluetooth headphones, and record your voice from this computer's
  microphone by default. Settings > General > Microphone for notes can change it.
- Summaries no longer fail on long meetings, or when two run at once.
- The dictionary no longer doubles a word ending, and file names and paths are no
  longer learned.

## [v1.1.0-alpha.2] - 2026-12-10

An alpha for developers and testers, mostly fixing what testing on Ubuntu
turned up. Nothing changes in how Loudio works on macOS.

### 🚀 Highlights & Features
- **The rewrite engine installs from the app on Linux.** Clearer and Shorter
  needed llama.cpp installed by hand; now one button downloads it (37 MB on
  64-bit Intel and AMD), checked against its published digest.
- On Linux and Windows the Models page offers the engine above the rewriting
  models, where it is needed.

### 🐛 Fixed Bugs & Issues
- Opening Loudio a second time on Linux or Windows shows the copy already
  running, instead of starting another that overwrites its settings and history.
- On Linux and Windows the app no longer mentions fn, the Bar or macOS
  settings, and hides the switches for features that are only on macOS.
- The warning shown when a call's sound cannot be captured no longer sends
  Linux and Windows users to macOS System Settings.

## [v1.1.0-alpha.1] - 2026-12-09

The first 1.1 prerelease, for developers and testers. It replaces the
v1.1.0-beta.1 that was prepared but never published: 1.1 now goes alpha, beta,
release candidate, then stable. Full feature list: `docs/FEATURES.md`.

### 🚀 Highlights & Features
- **Dictate in any app (macOS).** Hold fn (or another key, or a second key),
  speak, let go: the text is typed at the cursor. Press twice for hands-free.
- **The Bar**, a thin line at the bottom of the screen that shows listening,
  working and results, opens on hover to a microphone, Take notes and Paste
  last dictation, and never takes the keyboard from the app in front.
- **Tones:** Exact, Light, Clearer and Shorter, all punctuated; Clearer and
  Shorter use a local model and are checked against what was said.
- **Editing by voice:** select text and say "make this shorter", "fix the
  grammar", "translate this to Hindi", "fix spelling" or "fix" and a word.
- **Dictionary that learns from fixes**, with a card on the Bar showing what was
  learned, the whole dictation, and the same mistake left elsewhere, fixed with
  one click.
- **Snippets**, spoken triggers typed exactly as saved.
- **Notes for calls:** you and the others recorded, speakers labelled, a
  summary with decisions and action items; offered when a call app starts.
- **History** of dictations (text only) and **file transcription**.
- **Models page:** 10 Whisper and 4 rewriting models as tables, with size,
  memory, fit for this computer, licence and source, and a suggestion of each.
- **Auto Detect** keeps each phrase in the language it was spoken in.
- **Help page** with every feature and voice command; **About** page.
- **Open at login** quietly in the menu bar (macOS and Linux).
- **Automatic updates**, with test builds on their own feed.
- **Android (experimental, build from source):** floating dictation through an
  accessibility service. Not part of the release downloads.

### 🧹 Changed
- Studio and compact mode are replaced by Home, History, Notes, Dictionary,
  Snippets, Tone, Models and Help, with Settings as a panel.
- System Readiness shows inside the main window, with where every file is.
- A Windows build is compiled in CI. Windows is not released yet.

### 🐛 Fixed Bugs & Issues
- Nothing is typed or noted over silence; Whisper's invented "Thank you." is
  caught. Word loops and repeated sentences are removed.
- Auto Detect no longer writes a sentence twice or strays from your languages.
- The old clipboard is never pasted; the clipboard is restored after typing.
- Sending a message (Enter) is no longer taken for a correction to learn.
- Two Unix-only calls stopped the app compiling on Windows.

## [v1.0.7] - 2026-09-04

### 🐛 Fixed Bugs & Issues
- **Updating Loudio on macOS took the microphone permission with it.** macOS
  pins a privacy grant to the app's designated requirement, and an ad-hoc
  signed build has nothing to name but its own code hash — so every new build
  failed the rule the permission was granted under, and capture was refused
  with no prompt to explain it. Builds are now signed with a stable
  certificate, whose requirement names the certificate rather than the code, so
  the grant survives an update. The release fails rather than publish a build
  that would regress this.

  Anyone updating from an earlier version has to clear the old records once,
  because macOS will not re-prompt while they exist:
  `tccutil reset Microphone io.github.sudsarkar13.loudio`. This is the last
  time it should be necessary.

- **A microphone request made while the window was hidden could sit unanswered
  for close to a minute.** Capture requested with the window off screen does
  not fail, it parks until the window is shown — one such request in the
  diagnostic log took 45.5 seconds, against 0.08–0.29 seconds for every request
  made with the window visible. The startup permission check now waits for the
  window rather than issuing a request that stalls, which matters most straight
  after an update, when Loudio relaunches into the background.

### 🧹 Changed
- The certificate is self-signed and free, so Gatekeeper is unaffected: first
  launch still needs right-click → Open. Removing that warning needs a paid
  Developer ID certificate, which the pipeline is already wired for.

## [v1.0.6] - 2026-09-04

Three faults that only showed up in an installed copy of Loudio, and were
invisible to a build run from a terminal.

### 🐛 Fixed Bugs & Issues
- **The macOS disk image opened as a plain list of files.** There was nothing
  to drag the app onto: the window carried no layout, so Finder arranged its
  contents alphabetically. The window position, icon sizes and the
  app-beside-Applications arrangement live in a `.DS_Store` written by
  `bundle_dmg.sh` through Finder, and the bundler skips that step whenever it
  sees `CI` set. It reported no warning and failed nothing, so v1.0.4 and
  v1.0.5 both shipped a disk image with no layout. The release now opts back in
  and refuses to publish an image whose layout is missing.
- **The installed app stopped reporting available FFmpeg and whisper.cpp
  updates.** Readiness invoked `brew` by name, and an app launched from Finder
  inherits launchd's minimal `PATH`, which contains neither Homebrew prefix. The
  lookup failed with "not found" and was read as "nothing to update", so the
  update badge simply never appeared once Loudio was installed rather than run
  under a development shell. Homebrew is now resolved by path.
- **The microphone stopped working after an in-app update, with no prompt and a
  raw error.** macOS ties a microphone grant to the app's code signature, so
  replacing the bundle invalidates it and capture is denied outright rather than
  re-requested. Loudio now explains that, and how to restore access, instead of
  printing `NotAllowedError`. The underlying cause needs a stable Developer ID
  signature; until then the permission must be re-granted after each macOS
  update.

## [v1.0.5] - 2026-09-04

### 🐛 Fixed Bugs & Issues
- **Speech in any language other than English was silently rewritten as
  English.** whisper.cpp defaults its language flag to `en` rather than
  auto-detect, and "Auto Detect" was never passed to the engine — so Hindi came
  out as English prose and looked like a bad transcription rather than a wrong
  setting. The chosen language, including auto, now always reaches the engine,
  and the detected language is read back from it.
- **The compact window disappeared after a reload on HiDPI displays.** Its
  position was saved in physical pixels and restored as logical ones, so each
  reload moved it further off-screen until it was gone. Positions are stored in
  logical pixels and clamped to a visible screen.
- **Recordings could capture the same speech twice, or produce a file that
  would not play.** A second recorder could start before the first had finished
  opening — two streams writing one buffer. The duplicated audio and the
  unplayable fragment were the same bug seen from two sides.
- **`.webm` recordings would not play back.** A recording whose header was
  missing is now repaired before playback rather than failing silently.
- **Loudio asked for microphone access on every launch, even once granted.**
  WebKit does not expose an existing OS grant to the page: its permission query
  is unimplemented, and device labels stay empty until capture succeeds *in that
  session*. Both signals therefore read as "denied" on every cold start. The
  grant is now remembered and quietly re-established at launch.
- **The Python environment could be built for the wrong CPU architecture.** A
  bare `python3` resolved to the system interpreter under a packaged app's
  minimal `PATH`, producing an x86_64 environment on Apple Silicon.
- **Translated text dropped sentences.** Devanagari sentence boundaries were not
  recognised, so a whole paragraph was translated as one unit and truncated.

### 🚀 Highlights & Features
- **System Readiness opens in its own window.** It was a full-screen overlay
  inside the main window, which conflated the studio you work in with the
  preflight that decides whether the studio can run. Installing a dependency can
  take minutes; the main window stays usable throughout. Reachable from the
  status indicator, from **Help → System Readiness…**, and automatically when
  something needs attention.
- **Translate into languages other than English.** whisper.cpp can only
  translate *to* English, so a local NLLB-200 model now handles the rest.
  Transcribe keeps the spoken language; Translate targets English by default, or
  a language you choose.
- **Choose the translation model size.** The smaller model downloads roughly 3
  GiB and the larger one roughly 7 GiB; the choice is yours rather than assumed.
- **Downloads refuse to fill the disk.** Multi-gigabyte model downloads check
  free space first and keep a 2 GiB reserve.
- **Diagnostic logging.** Microphone and window events are written to a rotating
  on-disk log, reachable from **Help → Open Diagnostic Logs…**, so an
  intermittent failure can be diagnosed after the fact instead of reproduced on
  demand.

### 🧹 Changed
- Bumped Next.js from 16.2.9 to 16.3.4.

### 🔧 Development
- **Dev-only agent bridge.** A loopback, token-authenticated bridge that exposes
  the running development build — its state, its log, a screenshot of any of its
  windows, and its test suites — to an AI coding agent over MCP. Compiled out of
  release builds entirely, not merely disabled.

## [v1.0.4] - 2026-08-25

### 🐛 Fixed Bugs & Issues
- **Stored settings were being overwritten with defaults on startup.** The
  persist effect ran on mount with the default settings while loading was gated
  behind the readiness check, so anyone who quit before the app finished starting
  lost their settings — since v1.0.3 that included the custom vocabulary and
  every learned correction.
- **Keyboard shortcuts stopped working in compact mode on Linux.** Menu
  accelerators belong to the GTK menu bar, so hiding it for compact mode disabled
  `Ctrl+O`, `Ctrl+Enter`, `Ctrl+K`, `Ctrl+Shift+M` and the rest. They are handled
  directly while the bar is hidden.
- **`Ctrl+Q` never worked on Linux at all.** The predefined Quit item takes no
  accelerator and muda assigns none on Linux, where macOS gets `Cmd+Q` from the
  system.
- **The menu bar flashed on every recording start and stop.** Toggling a
  recording rebuilt the whole native menu, and re-applying it re-shows the GTK
  menu bar. The menu is built once and updated in place.
- The readiness wizard reported `python3` and `app-local venv` as versions —
  a command name and a location. Both now report what is actually installed.

### 🚀 Highlights & Features
- **Loudio is packaged for the Snap Store and Flathub.** Both bundle FFmpeg and
  whisper.cpp, so there is no dependency setup step at all: install, launch,
  transcribe. The readiness wizard detects a sandboxed install and stops
  offering actions it cannot perform there.

### 🧹 Changed
- **The application ID is now `io.github.sudsarkar13.loudio`.** The old
  `com.loudio.desktop` asserted ownership of a domain this project does not
  control, which the stores do not accept. Settings, downloaded models, the
  Python environment and recordings are carried across automatically on first
  launch — the runtime directory is moved rather than copied, so a multi-gigabyte
  environment is not duplicated.

## [v1.0.3] - 2026-08-24

### 🚀 Highlights & Features
- **Transcription can be taught your vocabulary.** Settings takes a list of terms
  you actually use — product names, tools, acronyms — and they are fed to the
  engine as an initial prompt that is carried across every audio window. This
  steers decoding *before* the mistake happens, so "supabase" stops arriving as
  "super base".
- **Corrections are learned once and reused.** Editing a transcript proposes the
  change as a `heard → intended` pair; confirming it stores the pair and applies
  it to every later transcript. Confirming the same correction again raises its
  weight instead of storing a duplicate. Nothing is learned without confirmation.
- **Engine updates are detected, but only stable ones.** Loudio compares the
  installed `whisper.cpp` and FFmpeg against what the platform's package manager
  offers and reports an update only when the candidate is both a stable release
  and strictly newer. Snap channels are read from `latest/stable` alone, so a
  beta revision is never offered as an upgrade and a downgrade is never proposed
  as one.
- **Updates install only with consent.** An available update is shown, never
  applied. Installing takes a deliberate two-step confirmation in the readiness
  card.

### 🐛 Fixed Bugs & Issues
- Apple Silicon detection matched a hardcoded list of families, so an M5 reported
  as unknown and an M10 would have been read as an M1. Generation is now parsed
  from the brand string.
- The readiness wizard reported `python3` as the Python version and
  `app-local venv` as the Whisper version — a command name and a location, not
  versions. Both now report the real installed version.
- Release artifact verification matched every file in the bundle directory, so
  Tauri's own `bundle_dmg.sh` helper was treated as a release artifact and failed
  the check. Only `.dmg`, `.deb` and `.AppImage` files are considered, and the
  temporary `rw.*.dmg` scratch image is skipped.
- AppStream metadata used tags that only exist in AppStream 1.0, so validation
  failed on Ubuntu 22.04 while passing locally. The metadata now parses on both.

### 🧹 Changed
- **Intel macOS builds are no longer produced.** macOS is deprecating x86_64
  application support, so releases now ship a single Apple Silicon `.dmg`.
  Existing Intel installs keep working; they will not receive further updates.

## [v1.0.2] - 2026-08-22

### 🐛 Fixed Bugs & Issues
- Transcription on Linux now works end to end. `whisper-cli` installed as a snap
  cannot read dot-directories under `$HOME`, so audio and models are staged into
  `~/snap/whisper-cpp/common/loudio` before the engine is invoked.
- Model downloads are resumable and size-verified, then renamed into place, so an
  interrupted download no longer leaves a truncated model that fails silently.
- Engine stderr is drained and surfaced in the error message instead of being
  discarded, and child processes are killed on drop rather than orphaned.
- Microphone captures are always normalised to 16 kHz mono into a separate work
  directory, so history dedupe is unaffected.
- Linux dependency installation no longer routes through Homebrew.
- The Engine path field hinted `/opt/homebrew/bin/whisper-cli` on every platform.
  The placeholder now matches the platform actually running.

### 🚀 Highlights & Features
- The app menu is mirrored into a Linux tray indicator, and the in-window menu bar
  is hidden in compact mode where it cost roughly 14% of the window height.
- AppStream MetaInfo, a desktop-entry template and bundle metadata, so stores show
  the product name, description, MIT licence, icon and screenshots instead of a
  lowercase "loudio" with Unknown License.
- A DEP-5 machine-readable copyright at `/usr/share/doc/loudio/copyright`, which
  the package previously omitted entirely.

### 📦 Packaging & CI
- Packaging metadata is validated in CI and gated at release time: MetaInfo
  fields, the rendered desktop entry, built `.deb` control fields and every
  screenshot URL.
- The AppImage target was dropped; releases ship `.deb` and both macOS
  architectures.


## [v1.0.1] - 2026-06-28

### 🚀 Highlights & Features
- Recording history with per-capture dedupe, disk-usage reporting and legacy
  bundle-id migration.
- Platform-aware runtime profile labels, including Apple Silicon generation
  detection.

## [v1.0.0] - 2026-06-28

### 🚀 Highlights & Features
- First stable release: microphone capture with auto-transcribe on stop, audio
  file transcription, runtime bootstrap checks and the system readiness wizard.
- macOS (`.app`, `.dmg`) and Ubuntu (`.deb`) packaging.
