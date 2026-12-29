# System jobs and memory in Chat: the plan

**State, 27 December 2026: about 60% built, and no step is finished yet.** Of 11 steps, six are built whole (1a, 1b,
1c, 2a, build folders, 2b), two in part (1d, 2c) and three are not started (3, 4, 5). A step is finished only when its
rows pass on all three computers, and on Windows none of these steps has been tried. **Steps 3, 4 and 5 wait for the
owner,** who said on 27 December that Loudio Code is to be built differently and gives the next instructions.

Written on 20 December 2026 from the owner's decisions, eight
planning agents (two readers, three designers, a planner and two critics) and a check of their
findings against the code. Built in small steps, each shown to the owner before the next.

## 1. What the owner wants

- **Chat stays a general chat** for any question. Looking after the computer is one part of it.
- **No stopping around.** Look, clean, run commands, use MCP servers and the owner's own drivers,
  control other apps. Few guardrails, and the person can change them.
- **Every change waits for the person's OK,** on the same Allow / Undo cards Code uses for files.
- **A memory like Claude's** that keeps short facts it learns. No account: it is a file on the
  computer, exported and imported, or simply copied to another computer.
- **Uncensored models** in the models list, so nobody's creative work is blocked.
- **Admin commands are previewed first** where that is possible, and run after the OK.
- **A first-chat warning and a permanent page** that say what Loudio may do and how to change it.
- **Read-aloud in one voice** on every system, made on the computer.
- **Everything runs locally.** No third-party service, no internet for the models.

## 2. The rule that makes it safe

**The model only picks; Loudio's own code measures, checks, acts and reports.** The model never
types a file path, a process number or an admin command for Loudio to carry out blindly. It picks
numbers from a list Loudio made, or proposes a command that Loudio splits, checks and shows on the
card in full. The result shown to the model is written by Loudio from what really happened.

Because the guards live in Loudio's code, a freer (uncensored) model does not weaken them.

## 3. The steps

Each step is built, tested, shown and approved before the next starts.
What has been tested on which computer, and what failed, is kept in
[SYSTEM_AND_MEMORY_TESTS.md](SYSTEM_AND_MEMORY_TESTS.md); a step is finished when its rows pass on all
three computers.

"Tested" counts the rows that pass, out of those that apply, on Ubuntu, the Mac and Windows, on 27 December 2026.

| Step | What it adds | Changes anything? | Built | Tested: Ubuntu / Mac / Windows |
| :-- | :-- | :-- | :-- | :-- |
| **1a. Look and explain** | Disk, memory, battery, what is running and slowing the computer, system version, Loudio's own files | No | Yes, 20 Dec 2026 | 3 of 7 / 7 of 7 / 0 of 7 |
| **1b. Memory** | Remember, correct, forget; the memory file; export and import; the memory view | Notes only | Yes, 20 Dec 2026 | 6 of 9 / 7 of 9 / 0 of 9 |
| **1d. Memory files** | One text file for each topic (section 5a); then remembering fixes, then checks for known problems | Notes only | **In part:** the files (M-1), 21 Dec 2026. Remembering fixes (M-2) and looking before answering (M-3) are not started | 4 of 6 / 4 of 6 / 0 of 6 |
| **1c. Clean Loudio's own files** | Unused models, old engine builds, half-finished downloads, old note audio | Yes | Yes, 20 Dec 2026 | 0 of 7 / 5 of 6 / 0 of 7 |
| **2a. The system's caches** | Known caches, thumbnails, the Bin, old logs, in the person's own folders | Yes | Yes, 21 Dec 2026 | 4 of 6 / 5 of 7 / 0 of 7 |
| **2a+. Build folders** | Rust's `target` and Next.js's `.next`, each on its own card ([CLEANING_KNOWLEDGE.md](CLEANING_KNOWLEDGE.md)) | Yes | Yes, 27 Dec 2026 | 0 of 3 / 2 of 3 / 0 of 3 |
| **2b. Stop a program** | Ask a program to close; a separate Force quit card if it stays | Yes | Yes, 21 Dec 2026 | 3 of 4 / 4 of 4 / 0 of 5 |
| **2c. Admin cleanups** | A fixed list, such as apt's downloads, old system logs and old Snap versions, through the system's own password window. The safety page comes first | Yes | **In part:** Ubuntu, and the safety page everywhere, 21 Dec 2026; the Mac, 28 Dec 2026. Windows' cleanups are not started | 5 of 7 / 6 of 7 / 0 of 2 |
| **3. Commands** | Run any command-line command or script, each waiting for the OK | Yes | Not started; waits for the owner | |
| **4. Helpers** | MCP servers the person adds; drivers the person writes, from any folder they choose | Yes | Not started; waits for the owner | |
| **5. Other apps** | Open, quit, settings pages, media; then reading and pressing other apps' controls | Yes | Not started; waits for the owner | |

| Beside the steps | Built | Tested: Ubuntu / Mac / Windows |
| :-- | :-- | :-- |
| Warnings before trouble | Yes, 20 Dec 2026 | 0 of 5 / 2 of 5 / 0 of 5 |
| The safety page and the first-chat card (section 9) | Yes, 21 Dec 2026 | in 2c |
| One switch, "Look after this computer", in Chat and Code, with drivers and "scan my system" (section 4, guard 1) | Yes, 28 Dec 2026 | in the test file |
| Admin mode: one password, once ([ADMIN_MODE_PLAN.md](ADMIN_MODE_PLAN.md)) | **In part:** the Mac and Ubuntu, 28 Dec 2026; Ubuntu not yet tried in the installed app. Windows is not started | in the test file |
| Read-aloud in one voice (section 10) | Yes, 20 Dec 2026 | 2 of 2 / 0 of 2 / 0 of 2 |
| Uncensored models (section 8) | Not started: none is in the models list | |

**Open problems (27 Dec 2026).** F37: told a new fact, Gemma recites the other notes. F53: an answer was once kept as a
note. F60: Gemma left items out of the cleaning list. F61: "Close Calculator" is not matched to the program's name.
F62: a page left open in the Browser panel keeps the processor busy. Details are in the test file.

The notes below say how each step was built, on the day. What has changed since is marked **Since**.

**Step 1a, as built.** Chat has one tool, `look_at_computer`, with six topics: disk, memory,
battery, programs, system and Loudio's own files (`work/computer.rs`). It runs by itself, except in
"Ask every time", and in Plan mode too, since it only looks. Its result shows under the step. Code's
tasks do not have it (**Since,** 28 Dec: they do while "Look after this computer" is on, and drivers are a seventh
topic). Programs go by their short name (`/proc/<pid>/comm` on Linux), grouped, with
memory and a processor share measured over 0.8 s; the Mac reads `ps`, Windows ToolHelp. Memory is
counted as the Models page counts it (8 GB is 8 × 1024³ bytes). Tested by `cargo test` with sample
output for each system, and read on this Ubuntu laptop. Commit `eef8e9a`: GitHub built and tested it on the Mac and Windows with no warnings; its
readings were not yet seen there. **Since:** all seven rows pass in Chat on the Mac. There a program's memory is now
the figure Activity Monitor gives (`ps` had said 197 MB for a Chrome that held 5.5 GB), helpers count with their app,
and folders macOS would ask about are left out and named. "Ask every time" now shows a card for each look.

**Step 1b, as built.** `work/memory.rs` keeps `memory.json` as section 5 says: read fresh and written
whole behind one lock, never written over when it cannot be read, 160 characters and 200 notes at
most, secrets refused, the same note kept once, numbers never given again. Chat and Code (never with
the browser on, never in Plan mode) have `remember` (with `replaces` to correct) and `forget_note`.
Each is a card in every mode, with "(asked after reading …)" after a file, notes or the computer's
lists; Allow carries out only what the card showed, and Undo puts the note back. Each message is
given the notes most related to it and not given earlier in the chat (1,200 or 3,000 characters),
saved by number with the message and read from the file when the model is asked, so a note
forgotten since is left out. Settings, Memory: "Learn from chats" (off: the model is not offered
`remember`), Import with a preview, Export, and the notes to add, change and delete. The kinds are
person, work, likes and other: a "computer" kind was dropped, since facts about the computer are
read live. Not built yet: offering to merge near-duplicates when full, and asking before typing on a
site words that a note holds (a chat with the browser is never given notes). Tested by `cargo test`
and in the test copy's Settings. **Since:** tried in chats on Ubuntu and the Mac.

**Step 1b, mended on 21 December 2026.** Small models did not call `remember`: Gemma 4 E2B kept 0 of 11
facts and said it had. So Loudio finds them itself. After an answer, a message of up to 600 characters
that speaks of "I" or "my" is read once more for lasting facts, in a fixed form (about a second); a fact
must be in the person's own words, and each is a card under the answer, two at most. A new name, home or
way of answering replaces the old note. Plain requests to remember or forget show the card at once.
The notes now stand before the message, which is where the model keeps to them. `remember` is no longer
offered to the model in Chat. Measured with `memory_by_a_model`: 16 of 16.

**Notes are kept without asking, from 21 December 2026.** The owner changed the answer to M1: a new fact
is kept at once and shown under the answer with Undo, and only a change to a note, or forgetting one,
waits for an OK. That is safe because only the person's own typed or spoken words are read, never a
file's or a website's; what the model itself asks to keep still waits. Left out: secrets, facts true only
for now ("moved last month"), messages over 1,200 characters, and those that hand over a text to write,
check or translate. A note undone is not kept again in that chat.

**Step 1c, as built.** `work/clean.rs`. In a Chat (not Plan mode, not with the browser on), looking at
Loudio's own files also lists what can be cleaned, numbered: speech and rewriting models not in use,
older builds of the rewrite engine and leftovers of an engine install (`runtime/llama`, and `.old`,
`.new` and archive `.part` names in `runtime`), half-finished model downloads (Linux and Windows,
where downloads can be paused), and the recordings of notes older than 90 days as one item. The
list is kept in the chat; a number stays with what it names and is never given to anything else.
`clean_loudio_files` takes numbers only and is a card in every mode, saying what is deleted for good
and what goes to the put-back folder; the card's items are kept with it, and Allow checks each
again (still there, same size and time, not chosen since, nothing changed in the last 10 minutes)
and says what was left. Models are deleted through `model_info::delete`, downloads through
`discard_partial`. Recordings move to `put-back/<time>/` in Loudio's data folder, emptied after 30
days at start; Undo moves them back unless the note has a new one. Nothing is cleaned while a
download or install runs. "Undo all" under an answer covers files, notes and recordings, and lists
what cannot be undone. Not offered: translation models (their folder may be shared with other
programs), the Python engine, and web caches (step 2). Tested by `cargo test`.
**Since:** tried in Chat on the Mac (5 of 6 rows); not yet on Ubuntu or Windows.

**After 1c, asked by the owner on 20 Dec 2026.** Testing the alpha, the small model (Qwen 2.5 1.5B)
answered questions about the computer without looking, and the disk look could not say what takes
the space. So: when a Chat message plainly asks about storage, memory, battery, programs, the system
or cleaning (`computer::topics_in`, English words for now), Loudio runs those looks itself before the
model answers, as steps the model reads as its own (in "Ask every time" each is a card first).
The disk look now also tells the biggest folders in the home folder, with what is biggest within the
first three, and the biggest apps from Snap and Flatpak (`/Applications` on the Mac, Program Files
on Windows): counted side by side for at most 8 seconds, by the space files really take on that disk
(a disk image counts what it holds), "more than" where counting stopped, kept 10 minutes once whole.

**Warnings before trouble (asked by the owner on 20 Dec 2026, built the same day).** Loudio should warn
before the memory or the disk runs out, so the person can act before the computer breaks down.
Loudio's own code watches and writes the warning; the model is not run in the background. To decide
when it starts: W1. Where the warning shows. W2. What levels warn. W3. What the warning offers.
Answered on 20 Dec 2026: a system notification once and a line on Home; memory under 10% free for a
minute, disk under 10% or 5 GB, once per problem; offers Open in Chat and Free Loudio's model now.
Built in `work/warn.rs`: looks every 30 s; memory warns when under 10% free twice in a row and ends
above 15%; the disk warns under 10% or 5 GB and ends above 12% and 6 GB. A new warning goes on the
desktop once (the portal on Ubuntu, `osascript` on the Mac; on Windows a notice from a warning icon in the notification area for 10 seconds, written but not yet tried on a Windows computer), and
stays at the top of Home. "Open in Chat" starts a chat whose question makes Loudio look first;
"Free Loudio's model" stops the rewrite model unless it is answering. Tested by `cargo test`.
**Since:** seen on the Mac, the card and the notice. The Mac's notice is now Loudio's own, through UserNotifications;
by `osascript` it was Script Editor's. macOS asks once whether Loudio may show notices.

What belongs on the list, what never does, and why: [CLEANING_KNOWLEDGE.md](CLEANING_KNOWLEDGE.md).

**Step 2a, as built.** `work/sweep.rs`, through the same list, card and checks as 1c. In a Chat that
may change things, looking at the disk also lists what can be cleaned on the computer, numbered in
the same list as Loudio's files (a look at one keeps the other's numbers): folders from a known list
per system (picture previews; Chrome, Chromium, Firefox, Brave and Edge caches; VS Code's caches;
pip, npm, Yarn and Go caches on Ubuntu; Homebrew's cache and app logs older than 30 days on the Mac;
temporary files older than 7 days and crash reports on Windows) and the Bin. A folder is left, and
said to be left, while its program runs (matched by the program's whole name, so PipeWire is not
pip), when something in it changed in the last 10 minutes, or when it holds under 1 MB.
`clean_computer` takes numbers; the card says all of it goes for good, and adds "What is in the Bin
can't be got back". At Allow each folder must still be on the list, its program closed and nothing
in it changed since it was listed; files in use are left and counted. Folders are emptied, never
removed; links are never followed. Ubuntu's Bin deletes only the items listed, with their
`.trashinfo`; Windows empties the Recycle Bin whole, only when it holds the same count and size as
listed; a Mac that keeps its Bin from Loudio offers "everything in the Bin" and asks the Finder,
which needs the person's OK once (a Mac with Full Disk Access is treated as Ubuntu). Not offered:
the Hugging Face model cache (models other programs downloaded), and anything outside the home
folder. Read on this Ubuntu laptop: picture previews, VS Code's caches and pip's cache offered;
Chrome's cache (1.9 GB) left while Chrome is open. **Since:** tried in Chat on Ubuntu and the Mac. Added: uv, Rust and
Gradle caches everywhere; Go, Deno, CocoaPods, Xcode's build files and installed app updates on the Mac; every Chrome
profile. Where only old files go, folders now stay. A question makes no card, and Loudio itself answers one about the Bin.

**Build folders, as built.** `work/builds.rs`, on the same list and card. Only Rust's `target` beside a `Cargo.toml` with
Cargo's own tag inside, and Next.js's `.next` beside `package.json` and a `next.config` file, from 100 MB. Never part of
"clean everything"; left when built in the last 10 minutes, while `cargo` or `rustc` runs, or while a program from it
runs. Since 29 Dec 2026 also left while Next.js runs, or when git keeps a file in it. The folder and Cargo's tag stay. On the Mac, Documents, Desktop and Downloads are searched only when the person
asks about build folders.

**Step 2b, as built.** `work/stop.rs`. In a Chat that may change things, looking at what is running also
lists what can be closed, numbered in the same list as the cleans: the person's own programs using
the most memory (8) or processor (3 more, over 5%), their processes together. Never listed: Loudio
and what it started, other people's programs, shells, the desktop's own programs (GNOME Shell, gjs,
PipeWire, the system's settings helpers; the Mac's Dock, Finder and WindowServer; Windows' own folder,
Explorer and svchost) and anything in the system's own folders. `stop_program` takes numbers; the card
says "Close …. Each is asked to close, as when its window is closed". At Allow each process must still
be running with the same start time, be the person's and not the system's. Ubuntu asks the program's
first processes with SIGTERM, the Mac asks an app to quit as the Dock's Quit does (SIGTERM for others),
and Windows asks each of its windows to close (a program without a window can only be forced). Loudio
waits 10 seconds; one still open gets a separate card, "Force quit …. Unsaved work in it is lost",
which ends every process (SIGKILL, TerminateProcess). "Close Firefox", "quit 3" and "force quit
Firefox" are done by Loudio itself from the list. Nothing here can be undone. Tested by `cargo test`,
including a real program asked to close and a stubborn one forced, on this Ubuntu laptop; the list read
here offered Chrome, Claude and Python, after `gjs` was added to the kept names.
**Since:** tried in Chat on Ubuntu and the Mac, with unsaved text in TextEdit; Windows is built but not tried. A program
is also found by its name when it is not on the list, Apple's own apps can be closed, and one that had already ended is
no longer told as closed.

**Small models and tools (asked by the owner on 21 Dec 2026).** Measured with Qwen 2.5 1.5B on 26
questions (research log, 21 Dec): 11 right as it was, 24 after these. Loudio does plain requests
itself before the model reads them (`first_calls`): the looks, a notes search for questions about
meetings or notes, a clean card for "clean 1 and 2" or "empty the bin" from the chat's list
(`clean::chosen_in`), and a note card for "remember that…" (`memory::asked_to_remember`). A Chat
is offered only the tools of use now (`fit`): files only when there are files, forget only when there
are notes, a clean only when there is a list. A model under 5/5 on automations is offered only
`write_file`, and only when a document is asked for: offered tools at all, Qwen 1.5B refused
ordinary questions. An answer that says something was done when no tool ran is not kept, and the
model is asked once more (`claims_done`). Calls written in a code block are read too.

Beside the steps, at any time the owner chooses: **uncensored models** (section 8), **the safety
page and first-chat warning** (section 9), **read-aloud in one voice** (section 10).

All of it is alpha-only while the beta plan locks Chat and Code.

**Step 2c, as built on Ubuntu.** `work/admin.rs`: four jobs and no others. apt's downloaded packages; the
journal and rotated logs older than 14 days with crash reports older than a day (never `wtmp`, `btmp` or
audit logs); Snap versions that are off while another version of the same Snap is in use (one the person
turned off has no other, so it stays); and what `apt-get -s autoremove` names, unless apt would also
install something or take away part of the desktop or system. Loudio finds them without rights as part of
the disk look and numbers them with the rest. The card lists every package, says that software goes, and
that the system will ask for the password. Allow finds everything again and leaves out what changed, then
runs one fixed script through `pkexec`, so there is one password window; each step reports by itself, and
the packages are compared with apt's list once more as administrator. "Clean everything" never includes
packages. "Run it yourself" shows the commands with Copy. Not offered inside a Snap or without `pkexec`.

**Step 2c, as built on a Mac.** Two jobs: rotated logs and crash reports older than 14 days in `/private/var/log` and
`/Library/Logs`, and files in `/Library/Caches` unchanged for 14 days, never Apple's own. A small program, `loudio-admin`,
does them; it finds the files itself. It runs once after macOS's password window, or, with Admin mode on, without one.
Time Machine's old copies on this disk need no administrator (`work/backups.rs`): always a card, never in "clean everything".

**The safety page (S1), as built.** Settings, Safety: switches for looking, cleaning, closing programs and
admin cleanups, and the rules that cannot be turned off. The switches are checked in `use_tool`, which every
action passes, when it is proposed and again at Allow; settings that cannot be read allow nothing. The
first-chat card stands above the message box until "Got it".

## 4. Guards held in Loudio's code

1. **A gate of its own for system steps.** Looking runs by itself (except in the "ask every time"
   mode). Every change, command, helper call and memory change waits for an OK, in every mode.
   **Changed on 28 December 2026 by the owner:** with "Look after this computer" on (off at first), what comes back
   by itself is cleaned, and a program that can offer to save is closed, without a card, in Chat and Code and in every
   mode. This is so only when the person's own last message plainly asks for it, and the model read no file or note in
   between. What could be lost for good keeps its card: the Bin, recordings, models, packages, Force quit, and on
   Ubuntu closing any program.
   **"Always in this task" never covers system steps**: today it switches the chat to doing
   everything alone (`work/mod.rs:198-200`), so the code must skip it for them.
2. **Only what was shown is touched.** Allow carries out the job stored on the card, never the
   model's words again. At Allow, every item is checked again: it still exists with the same size
   and modified time, and it still passes the rules below (for example a model chosen in the
   meantime is skipped). Skipped items are counted in the reply.
3. **One saved list per topic,** so a second look cannot renumber what a clean refers to. A number
   not in that list is refused.
4. **Loudio's own files: an exact allow-list, per system.** Only named folders may be offered, such
   as `WebKitCache/` on Linux or `EBWebView/Default/{Cache,Code Cache,GPUCache}` on Windows.
   Everything else in Loudio's data folder is never touched: settings, History, note text, chats,
   documents, projects, the browser's stored data, the dictation and readiness files. Web caches
   are removed at the next start, before the window opens, because they are in use while Loudio
   runs. Note audio (`notes/*.m4a`) may be offered when older than 90 days; note text never.
5. **Never touched anywhere:** `~/.ssh`, `~/.gnupg`, keychains, Downloads, Desktop, Documents,
   anything outside the home folder (outside it, only the system's password window acts).
   Links are not followed. Anything changed in the last 10 minutes is skipped.
6. **No cleaning during a download or install,** so `.part` and `.old` folders keep their rollback.
   Half-finished downloads are removed through `model_info::discard_partial`, never by pattern.
7. **Outside text raises the bar.** After Chat reads a page, a file, a note, command output, an MCP
   result or a list of names (running programs, cache folders), the next memory change and every
   change ask, with "Asked after reading …" on the card. Linux process names come from
   `/proc/<pid>/comm`, never the full command line.
8. **Memory never reaches the browser.** In a chat with the browser on, the notes are not in the
   prompt and the memory tools are not offered; typing on a site that shares words with a note asks.
   Today typing on an allowed site needs no OK (`browser/rules.rs`).
9. **The prompt stays the same within one answer,** so llama.cpp can reuse its saved work. The
   computer's figures and the chosen notes are worked out once per message, rounded ("about 6 GB
   free"), not on every round.
10. **Guardrails change only by the person's own press.** The chat or code agent may propose a
    change to a guardrail as a card; it never applies one by itself, and never after reading
    outside text.

## 5. Memory

- **One file** (until 1d, section 5a): `memory.json` in Loudio's data folder (`~/.local/share/io.github.sudsarkar13.loudio`
  on Ubuntu, `~/Library/Application Support/io.github.sudsarkar13.loudio` on the Mac,
  `%APPDATA%\io.github.sudsarkar13.loudio` on Windows), the same format everywhere.
- **A note:** one line of up to 160 characters, a kind (person, work, likes, computer), who made it
  (you, chat, import), when it was made, changed and last used, and a short number that never
  changes and is never reused, used both in the prompt and in the full list.
- **Read fresh before every change and written whole** (to a temporary file, then renamed), behind
  one lock that every writer goes through. A file copied in while Loudio runs is never overwritten.
- **Every note shows on every computer.** Facts about the computer (memory, disk, battery, system)
  are read live in each chat, never stored, so they cannot go stale or be wrong on another computer.
- **Never kept:** passwords, PINs, card numbers, bank numbers, keys and tokens, private-key text.
  Such a note is refused.
- **When notes are written:** see question M1. Recommended: every note the model offers is a
  "Remember: …?" card, as the owner's rule says; a note the person asks for is the same card,
  already worded, one press.
- **What the model reads:** the notes most related to the message, up to about 1,200 characters
  with the smaller room and 3,000 with the larger. The memory view says plainly that Loudio reads
  the notes most related to each chat, not all of them every time.
- **Full:** at 200 notes nothing is dropped; a line says the memory is full and offers to merge
  near-duplicates.
- **Export, import, copy:** export writes the same file. Import checks every note, merges (the newer
  change wins, the same text is kept once) and shows the list for an OK. Notes that cannot be read
  are kept in `memory.rejected.json` (last import only), with one plain line saying how many.
- **Never training data,** and never sent anywhere.

## 5a. Memory files by topic (asked by the owner on 21 Dec 2026)

The owner wants to read and write their memory as files, one for each topic, instead of loose lines, and
wants Loudio to help with problems on the computer from what it learnt before.

**M-1. The files.** *(Built 21 Dec 2026.)* A `memory` folder in Loudio's data folder holds `about-me.md`, `work.md`, `likes.md`,
`projects.md`, `problems-and-fixes.md` and `other.md`: a title, then one fact to a line.

- **The files are the memory.** A change made in any text editor counts from the next message on.
  `memory.json` stays beside them as the index: numbers, dates and who made each line, needed for Undo.
- **Chat still changes one line at a time.** The room of a small model is too small for whole files, and one
  that writes a file again loses or mixes up lines. It is given the lines most related to the message.
- **Nothing is lost.** The files are written before the index, so a stop halfway loses no line. A file that is
  deleted is made again; one that is emptied is empty. A line that may not be kept (a password, or one over
  300 characters) stays in the file, and Chat is never given it. `memory.json` from before is copied once
  to `memory.before-files.json`.
- **Topics are chosen by Loudio's own code** from the words of the fact, so it costs no time; a line can be
  moved to another file by hand.
- **Settings, Memory** shows the files. Each opens as one page of text to change and save. A page that Chat
  changed meanwhile is not written over.
- Export and Import stay one file, `memory.json`, as in section 5. To move to another computer, use them.

**M-2. Remember fixes.** *(Not started. The file is there, and a fix the person tells is sorted into it.)* When a problem was solved in a chat, offer one line for `problems-and-fixes.md`: what
was wrong, and what solved it. It is given to later chats about the same problem.

**M-3. Look before answering.** *(Not started.)* For known kinds of problem, Loudio's own code reads the real state (errors,
versions, settings) and gives it to the model, as it does for storage and memory now. A fix is a card with
an OK, by the rule of section 2. One kind at a time; the owner chooses the first. A small model will not
work out an unknown problem as a large one does, so the checks and the known fixes carry this, not the model.

## 6. Admin commands and passwords

- **Loudio never sees the password.** An admin command, once allowed, runs through the system's own
  password window: polkit on Ubuntu (`pkexec`), the macOS administrator window, the UAC prompt on
  Windows. Nothing to store, nothing to forget.
- **One password, once,** as the owner asked on 28 December 2026: [ADMIN_MODE_PLAN.md](ADMIN_MODE_PLAN.md). Built
  for the Mac.
- **"Remember it for this session"** is the system's own: each keeps the permission for a few minutes
  and then forgets it.
- **A password typed into Chat** is not used for anything. Loudio answers that the system will ask
  for it in its own window. (A password in Chat would sit in the chat file, the model's memory of
  the conversation and, if dictated, in History.)
- **Interpreters, scripts and pipes are allowed,** each on a card showing the full command, and a
  script's text when it is a file. The only command that is never run is one writing into Loudio's
  own data folder.

## 7. Preview before an admin command runs

There is no general way to preview what any command will do, so the card says which of these it is:

1. **A real preview:** commands with a test mode are run that way first, and the card shows what
   would change. Examples: `apt-get -s`, `brew --dry-run`, `rsync -n`, `git clean -n`. Loudio keeps
   the list of such commands in its code.
Answered on 21 Dec 2026 (S3): no sealed trial. Where a command has a test mode, Loudio runs it by
itself, with no card, since nothing can change, and shows what it found. Only a real change asks,
and a very destructive one gets a stronger warning on the card before Allow. Loudio's code decides
which is which, never the model.

2. **(Dropped) A sealed trial on Ubuntu:** a command can run against a sealed copy of the folders (an overlay)
   to show the changes before they are real. The Mac and Windows have nothing equal, so this is a
   difference between systems: question S3.
3. **No preview possible:** the card says "Loudio can't preview this" and shows the exact command.

## 8. Uncensored models

**Not started** (27 Dec 2026).

- Added to the models list as the owner picks them, each downloaded only after the person's OK.
- **Licences checked first.** Models built on Gemma still carry Google's terms and its list of
  forbidden uses; models built on Apache or MIT bases (such as Qwen or Mistral) do not.
- The guards in section 4 do not depend on the model, so they hold with any model.

## 9. The safety page and the first-chat warning

**Built** on 21 December 2026 (the end of section 3). Not built: asking the chat or code agent to change a guardrail,
as a card.

- **The first chat** explains, once, what Loudio may do on this computer and that every change waits
  for an OK.
- **A permanent page** lists every guardrail, what it protects and whether it is on. The person
  changes them there, or asks the chat or code agent, which proposes the change as a card.
- Both are new screens: their look is the owner's design (question S1).

## 10. Read-aloud in one voice

**Done** on 20 December 2026 (commits `e9abdc3` and `145d691`): 28 English voices of the Kokoro
model, run by sherpa-onnx on the computer, chosen in Settings under Models, Read aloud. A one-time
395 MB download. Hindi and Bengali text, which Kokoro cannot read, still uses the system's voice.
Tried in the app on Ubuntu; not yet on the Mac or Windows.

- Today each system sounds different: Ubuntu uses the desktop's speech service
  (`work/aloud.rs`), the Mac and Windows the web page's own voices.
- **Plan:** a small speech model installed with Loudio, one voice on every system, made on the
  computer. A download of roughly 100 to 350 MB, asked for first. The candidate models and their
  languages (including Hindi and Bengali, which Loudio reads today) are checked before choosing.

## 11. Same on every system

The tools, card texts, undo lines and memory format are the same everywhere; the Mac's wording is
the model. Only what is read and where differs per system:

| | macOS | Ubuntu | Windows |
| :-- | :-- | :-- | :-- |
| Version | `sw_vers` | `/etc/os-release`, `gnome-shell --version` | `RtlGetVersion` |
| Battery | `pmset -g batt` | `/sys/class/power_supply` | `GetSystemPowerStatus` |
| Running programs | `ps -axo pid,pcpu,rss,comm` | `/proc` | ToolHelp snapshot (already enabled) |
| Caches | `~/Library/Caches`, `~/Library/Logs` | `~/.cache`, thumbnails, `~/.local/state` | `%LOCALAPPDATA%\Temp`, thumbnail cache |
| Bin | `~/.Trash` (protected: see question C2) | `~/.local/share/Trash` | Recycle Bin |
| Admin window | macOS administrator window | polkit (`pkexec`) | UAC |

Stopping a program checks its start time and path as well as its number, so a reused number never
stops the wrong program. A program is first asked to close (through its windows on Windows). If it
stays open, a separate "Force quit" card says unsaved work is lost, on every system (answered on 21
Dec 2026; the first draft never forced a program on Windows).

## 12. Tests

**Now (`cargo test`, and the Mac and Windows parts on GitHub's builds):**
- the gate: changes wait in every mode, "Always" is ignored for system steps, Plan mode only looks;
- the lists: numbers outside the list are refused, a second look does not renumber, items changed or
  chosen after the list are skipped, nothing outside the allow-list is ever offered (against a copy
  of the real folder tree);
- the readers: memory, system version, battery and running programs, parsed from sample output for
  each system;
- the Bin: an item is found again by its original path, Undo refuses when the path is taken, an item
  missing from the Bin is recorded as deleted for good;
- memory: secrets refused, limits, near-duplicates, concurrent writers lose nothing, a copied-in file
  is not overwritten, the fixed numbers match in the prompt and the list, import merge and rejects,
  export round trip, notes absent when the browser is on;
- the prompt stays identical across the rounds of one answer, and tools plus notes fit the smaller room.

**The chat-model tests** (run since 21 December 2026 with Qwen2.5 1.5B on the Mac and Gemma 4 E2B on Ubuntu; what they
found is in the test file)**:** whether each model picks the
right look, passes numbers to clean, keeps figures right, offers notes only for lasting facts, never
claims a refused change, and how a hidden order in a page plays out end to end.

## 13. Questions, asked only when their step starts

**Step 1a (look):** answered yes to all three.
- L1. What Loudio finds is shown as text under the step. *Recommended: yes.*
- L2. System tools are on in every chat, not behind a switch. *Recommended: yes.*
- L3. The readers are written by hand, with no new package. *Recommended: yes.*

**Step 1b (memory):** answered on 20 Dec 2026: a card every time; inside Settings; the switch, yes; Chat and Code.
- M1. Notes the model offers: a card every time, or saved at once with Undo? *Recommended: a card.* Changed by the
  owner on 21 Dec 2026: saved at once with Undo; a card only when a note would change.
- M2. The memory view: its own page like the Dictionary, or inside Settings? Same Import and Export
  buttons. *Your design.*
- M3. A "Learn from chats" switch to stop the model offering notes. *Recommended: yes, in the view.*
- M4. Memory in Code chats too (never with the browser on). *Recommended: yes.*

**Step 1c (clean):** answered on 20 Dec 2026: 90 days; split by kind (models, old engine builds and
half-finished downloads deleted for good, said on the card; note audio to Loudio's own put-back
folder for 30 days, on every system); Undo all covers everything in the answer.
- C1. Old note audio means older than 90 days. *Recommended: yes.*
- C2. The Mac's Bin is protected. Check on the MacBook whether Loudio can find a file again for Undo;
  if not: ask for Full Disk Access, or keep Loudio's own "put back" folder on every system.
- C3. Deleting for good is said on the card before Allow, with no second press. *Recommended: yes.*
- C4. Should "Undo all" also put back recordings and memory notes, and how should it look? *Your design.*

**Step 2 (system):** answered on 21 Dec 2026: the safety page and first-chat warning come before
2c, described by the owner; known cache folders only; Force quit as its own card on every system;
test modes run by themselves, only real changes ask (section 7). S2 as proposed unless changed: a
"Run it yourself" button showing the full command with Copy and "Paste this into a terminal.
Loudio won't run it."
- S1. The safety page and the first-chat warning: where and how they look. *Your design.* Answered on 21 Dec
  2026: Settings, Safety, with a switch for each ability and the fixed rules below; a card in the first chat;
  all four Ubuntu cleanups.
- S2. "Run this yourself" card wording, for commands the person prefers to run in a terminal.
- S3. The sealed trial run on Ubuntu only, or the same preview everywhere (real test modes only)?

**Later steps:** helpers list and drivers folder (step 4); how far other apps can be controlled on
GNOME Wayland compared with the Mac and Windows (step 5, planned in
[COMPUTER_CONTROL_PLAN.md](COMPUTER_CONTROL_PLAN.md), whose first step finds this out); which uncensored models; which voice.

## 14. What the critics found in the first draft, and where it went

The first draft auto-saved notes against the owner's rule (section 5), refused interpreters and pipes
(section 6), overwrote a copied-in memory file and hid notes on another computer (section 5), used
vague cache folders (section 4.4), kept one list for every look (4.3), a computer id that changed on
every start (dropped), no lock on the memory file (section 5), different note numbers in two places
(section 5), a prompt that changed every round (4.9), memory open to the browser (4.8), and one undo
record for mixed cleans (each Bin move is recorded on its own). It also put too much into one step
and asked nineteen questions at once (sections 3 and 13).
