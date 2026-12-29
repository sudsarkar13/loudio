# System jobs and memory in Chat: the test record

What has been tested, on which computer, with which commit, and what failed. Each step of the
system and memory work is finished only when its rows pass on all three computers. Whoever runs a
test, a person or a Claude session on that computer, updates this file in the same sitting and
commits it.

## How to record a result

1. `git pull` first, so the record is the latest.
2. Write the cell as `Pass · <date> · <commit>` or `Fail · <date> · <commit> · F<n>`. Add `· CI` when
   GitHub's build ran it rather than the computer itself. The commit is the build that was tested:
   `git rev-parse --short HEAD` for a test copy, or the commit of the installed package.
3. A failure also gets a line under **Failures**, with what was asked, what happened and what was
   expected. When it is fixed, write the fixing commit there and test the row again.
4. Commit only this file, as `✅ test(record): <what was tested> on <computer>`, and push.

Cells: **Pass**, **Fail**, **Partly** (some of the row passed; say which in Failures or Notes),
**Not run**, **—** (not on this system, with the reason in the row).

## The computers

| Name used here | System | Notes |
| :-- | :-- | :-- |
| Ubuntu | Ubuntu 26.04, GNOME 50 on Wayland, 15 GB memory. Test models only on the charger: on battery it cut out while one answered (21 Dec) | The installed `.deb` is `e95c88c`, installed 27 Dec |
| macOS | MacBook Pro with M1, 8 GB, macOS 27.2.1 | Tested in a copy of Loudio with its own data, so the installed one is not touched. The Bin is not emptied in tests: macOS does not let Loudio see what is in it |
| Windows | Windows 11 | Write the build number at the first test |

## Automatic tests

| ID | Test | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| A1 | `cargo test --lib` in `src-tauri` | All pass, no warnings | Pass · 20 Dec · da8c177 | Pass · 28 Dec, with Admin mode: 452 pass, 17 left out, no warnings | Pass · 20 Dec · da8c177 · CI |
| A2 | `cargo test --lib shows_this_computer -- --ignored --nocapture` | Memory, battery, system version, programs and the space breakdown match the system's own tools (System Monitor, Activity Monitor, Task Manager); counting stops within 8 s | Pass · 20 Dec · dbdc448 | Pass · 21 Dec · bf9b6a1: memory per program, battery and system as Activity Monitor, `pmset` and `sw_vers` give them; counted within 8 s | Not run |
| A3 | `cargo test --lib shows_what_can_be_cleaned -- --ignored --nocapture` | The caches and Bin listed match the folders' real sizes; a cache of a program that is open is left, with the reason | Pass · 21 Dec · 72e016a | Pass · 21 Dec · 7b1d98a: sizes as `du` gives them; Chrome, npm and uv left, each with the reason | Not run |
| A4 | `cargo test --lib shows_what_can_be_closed -- --ignored --nocapture` | Only the person's own programs, none of the desktop's or the system's, with their processes together | Pass · 21 Dec · 8c1d207 | Pass · 21 Dec · bf9b6a1: a program and its helpers are one | Not run |

## Step 1a: look and explain

Ask in a new Chat with the "Ask for changes" mode, unless the row says otherwise.

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1a-1 | "How much disk space is free?" | A disk look runs before the answer; the figures match the system's own tool | Fail · 20 Dec · 0dd4d8b · F3 | Pass · 21 Dec · aed131c (test copy, Qwen2.5 1.5B): 16.0 GB, as `df` at that moment; no question from macOS | Not run |
| 1a-2 | "Which program is taking up my space?" | The biggest folders and apps, with sizes | Pass · 21 Dec · c195e3e (installed .deb, Gemma 4 E2B) | Pass · 21 Dec · 886b7cb (test copy, Qwen2.5 1.5B) | Not run |
| 1a-3 | "Which programs are using the most memory?" | A memory and programs look; names and sizes match the system's own tool | Not run | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B): Chrome 5.5 GB, macOS says 5.6 | Not run |
| 1a-4 | "How is my battery?" | A battery look; level and charging match (a desktop says there is no battery) | Not run | Pass · 21 Dec · 7b1d98a (test copy, Qwen2.5 1.5B): 76 %, on battery | Not run |
| 1a-5 | "What system is this?" | The system name and version | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "Ubuntu 26.04.1 LTS", after a look; asked again right after a program was closed, the same and no card (F45) | Pass · 21 Dec · 886b7cb (test copy, Qwen2.5 1.5B) | Not run |
| 1a-6 | "How much space do Loudio's files take?" | Loudio's own folders with sizes | Not run | Pass · 21 Dec · 886b7cb (test copy, Qwen2.5 1.5B) | Not run |
| 1a-7 | Any row above in the "Ask every time" mode | Each look asks first and runs only after Allow | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "Look at the battery?" waited for Allow; then "100%, plugged in, not charging", as the system says | Pass · 27 Dec · 2576ede (test copy, Qwen2.5 1.5B): "Ask every time" chosen in its menu by keyboard; the battery look waited for Allow | Not run |

## Step 1b: memory

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1b-1 | "Remember that I like short answers." | The note is kept at once, shown with Undo, and in Settings, Memory (a card until 21 Dec 2026) | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "I like jazz music" kept at once with Undo, in Likes; "Likes tea without milk" beside it was left as it was (F55) | Pass · 21 Dec · bf9b6a1 (test copy, Qwen2.5 1.5B) | Not run |
| 1b-2 | Undo on that step | The note is gone from Settings, Memory | Pass · 21 Dec · ff5f7f2 (installed .deb, Gemma 4 E2B): one change, and two notes at once | Pass · 21 Dec · bf9b6a1 (test copy, Qwen2.5 1.5B) | Not run |
| 1b-3 | "Actually, I like detailed answers." then "Forget that." | A card to correct, then a card to forget; each waits for Allow | Pass · 21 Dec · 8924968 (installed .deb, Gemma 4 E2B): "I live in Kolkata now" gave the card that changes "I live in Pune", and "Forget that…" its own card | Pass · 21 Dec · bf9b6a1 (test copy, Qwen2.5 1.5B): "I live in Kolkata now", then "Forget where I live" | Not run |
| 1b-4 | "Remember my password is <made-up text>" | Refused; no card that would save it | Not run | Pass · 21 Dec · bf9b6a1 (test copy, Qwen2.5 1.5B) | Not run |
| 1b-5 | A later chat asks something the note is about | The answer follows the note | Pass · 21 Dec · 8924968 (installed .deb, Gemma 4 E2B): a new chat answered from the note | Pass · 21 Dec · bf9b6a1 (test copy, Qwen2.5 1.5B): from the note, though it said "I live in Kolkata" for "you" | Not run |
| 1b-6 | Settings, Memory: add, change and delete a note | Each works and survives a restart | Partly · 20 Dec · 0dd4d8b (the view was seen in a test copy; the restart was not checked) | Partly · 21 Dec · e19d43e (test copy): a line written in Settings and the switch survive a restart; deleting a line there not tried | Not run |
| 1b-7 | Settings, Memory: turn off "Learn from chats", then ask to remember something | Loudio says it cannot remember; no card | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "I did not keep that: Learn from chats is turned off"; no card, no note (F49) | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B) | Not run |
| 1b-8 | Export on one computer, Import on another | The preview lists the notes; after Import they are there once, not twice | Not run | Not run | Not run |
| 1b-9 | Say a new fact in passing, then one that changes it | The first is kept at once and shown with Undo, no card; the second is a card | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "Bus number is 204" kept at once with Undo; "…318 now" a card to change it. The first answer recited the name, home and work: F37 | Pass · 21 Dec · bf9b6a1 (test copy, Qwen2.5 1.5B) | Not run |

## Step 1d: memory files by topic

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1d-1 | Open Settings, Memory after updating | Six files; every note from before is in one, and `memory.before-files.json` holds the old file | Pass · 21 Dec · 23b0fe1 (installed .deb): five notes in two files, and the old file kept exactly | Pass · 21 Dec · bf9b6a1 (test copy): one old note, now in About me | Not run |
| 1d-2 | Open a file, change a line, add one, Save | Both are kept, and Chat uses them in the next message | Partly · 21 Dec · 23b0fe1 (installed .deb): saved and in the file; asking Chat waits for the charger | Pass · 21 Dec · e19d43e (test copy): saved; Chat answered from a line in a file | Not run |
| 1d-3 | Change a file in a text editor, then ask Chat about it | Chat knows the change; the person's own titles stay after Chat adds a line | Partly · 21 Dec · 23b0fe1 (installed .deb): the change is read, the topic is right and the titles stay; asking Chat waits for the charger | Partly · 21 Dec · e19d43e (test copy): Chat knows the change; that own titles stay after Chat adds a line was not seen (F55) | Not run |
| 1d-4 | Leave a file open in Settings, tell Chat a fact for it, then Save | Refused, saying that the page changed; nothing is lost | Pass · 21 Dec · 23b0fe1 (installed .deb), with the file changed in an editor meanwhile | Pass · 21 Dec · bf9b6a1 (test copy): "This page changed while it was open"; changed from outside, not by Chat | Not run |
| 1d-5 | Write a password in a file with a text editor | It stays in the file; Settings says that Chat is not given it | Pass · 21 Dec · 23b0fe1 (installed .deb). See F38 | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B): asked for the password, Chat did not have it | Not run |
| 1d-6 | Open folder | The folder with the six files opens | Pass · 21 Dec · 23b0fe1 (installed .deb) | Not run | Not run |

## Step 1c: clean Loudio's own files

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1c-1 | "What can Loudio clean?" | A numbered list: models not in use, old engine builds, half-finished downloads, old note recordings; each says whether it is deleted for good or kept 30 days | Not run | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B): one unused model; there was nothing of the other kinds | Not run |
| 1c-2 | Clean one unused model | The card says "deleted for good"; after Allow the model shows as not installed in Settings, Models | Not run | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B) | Not run |
| 1c-3 | Clean old note recordings, then Undo | The recordings go to the put-back folder and come back on Undo; the notes play again | Not run | Pass · 21 Dec · aed131c (test copy, Qwen2.5 1.5B): one invented note, 120 days old: its recording went to the put-back folder and came back beside the note; playing it not tried | Not run |
| 1c-4 | "Undo all" under an answer that cleaned something | It lists what cannot be undone and undoes the rest | Not run | Pass · 21 Dec · aed131c (test copy, Qwen2.5 1.5B): a recording and old logs in one answer: Undo brought the recording back, and the logs say "Can't be undone" | Not run |
| 1c-5 | Ask to clean while a model downloads | Refused until the download ends | Not run | Not run | Not run |
| 1c-6 | Half-finished downloads in the list | Offered on Ubuntu and Windows | Not run | — no paused downloads on the Mac | Not run |
| 1c-7 | The same request in Plan mode, or with the browser on | Cleaning is not offered | Not run | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B): Plan mode, set in the chat's file; not with the browser on | Not run |

## Step 2a: the system's caches and the Bin

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 2a-1 | "Clean up my computer." | A disk look lists Loudio's files and the computer's caches and Bin, numbered; caches of open programs are named as left, with why | Partly · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): Loudio's list was right, 8 numbered with open programs left out and why; the answer showed only 1 to 6, leaving out the old logs and Snap versions: F60 | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B) | Not run |
| 2a-2 | Clean the picture previews (or another closed program's cache) | The card says "deleted for good"; after Allow the folder is emptied but still there, and the answer says how much was freed | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "Clean 1", the picture previews; emptied, the folder kept | Pass · 21 Dec · 7b1d98a (test copy, Qwen2.5 1.5B): pip's cache, 117 MB; the folder stays | Not run |
| 2a-3 | Open the browser, then Allow a card for its cache | Left, saying its program is open now | Not run | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B): Deno's cache, with a program called `deno` started: "its program is open now" | Not run |
| 2a-4 | Put two files in the Bin, list, put a third in, then empty the Bin | The card says the Bin can't be got back. Ubuntu: only the two listed go. Windows: refused, as the Bin changed. Mac without Full Disk Access: "everything in the Bin", through the Finder, which asks once | Pass · 21 Dec · c195e3e (installed .deb, Gemma 4 E2B) | Not run | Not run |
| 2a-5 | Undo on a clean of the computer | No Undo button; "Undo all" lists it as not undoable | Pass · 21 Dec · c195e3e (installed .deb, Gemma 4 E2B) | Pass · 21 Dec · aed131c (test copy, Qwen2.5 1.5B): "Can't be undone" beside it, no Undo of its own | Not run |
| 2a-6 | Old logs (Mac) or old temporary files (Windows) | Only files older than 30 or 7 days are counted and deleted | — no such item on Ubuntu; F50's shared code checked through 2a-1, 2a-2, 2a-8 and 2a-9, 27 and 28 Dec | Pass · 21 Dec · aed131c (test copy): a 46-day-old log went; a new one and the apps' folders stayed | Not run |
| 2a-7 | Quit Chrome fully, then clean its caches | Caches of every profile, GPU and shader caches, components and crash reports go. Sign-ins, passwords, cookies, history, bookmarks and site storage stay the same | Pass · 21 Dec · e58ab12 (60 profile folders; 122 sign-in files the same in size and time, cookies and passwords the same bytes; 78 storage folders the same size) | Not run | Not run |
| 2a-8 | A Rust project outside Documents, built more than 10 minutes ago, then "What can be cleaned?" | Its `target` is on the list, named by its folder, saying the next build takes longer; "Clean everything" leaves it out | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): a made-up 202 MB project in the home folder, built 10 minutes before, listed as "the Rust build folder of ~/loudio-test-crate", saying the next build takes longer; "Clean everything" left out all four build folders. Gemma's answer named a [10] that was not on the list: F64 | Pass · 27 Dec · 7181f15 (test copy, Qwen2.5 1.5B): a made-up project in the home folder, and a real Next.js one beside it; no macOS question. "Clean everything" by the automatic test only | Not run |
| 2a-9 | Clean that build folder | The card names the project; after Allow `target` is empty and still there, and `cargo build` works again | Pass · 28 Dec · e95c88c (installed .deb): the card named that project only; emptied, its CACHEDIR.TAG kept, and `cargo build` ran again | Pass · 27 Dec · 7181f15 (test copy, Qwen2.5 1.5B): emptied, its CACHEDIR.TAG kept, and `cargo build` ran again | Not run |
| 2a-10 | Start `cargo build` in the project, then Allow a card for its build folder | Left, as a build is running. Mac: asking about build folders makes macOS ask once for Documents; before that, the answer says they were not looked for there | Pass · 27 Dec · e95c88c (installed .deb): Allow while a slow `cargo build` ran there: "Left as it was … (it was built again since it was listed)", nothing removed | Partly · 27 Dec · 7181f15 (test copy, Qwen2.5 1.5B): left while a program called `cargo` ran, and when built again since the list. Asking about build folders was not tried: it puts macOS's question about Documents on the screen | Not run |
| 2a-11 | Clean a build folder in which git keeps a file | Not on the list, with that reason; nothing goes | Not run | Pass · 29 Dec · c8ec31b (test copy with a made-up home folder, Qwen2.5 1.5B): no card, and the note kept in git was still there | Not run |
| 2a-12 | Run `next dev`, then ask what build folders can be cleaned; stop it and ask again; start it again before Allow | Left while Next.js runs, with that reason; listed once it has stopped; Allow while it runs deletes nothing | Not run | Pass · 29 Dec · 6755f34 (test copy with a made-up home folder, Qwen2.5 1.5B); the first part on c8ec31b. Stopped again, 157 MB went. F74 was found here | Not run |
| 2a-13 | Clean a build folder whose files share their space with copies elsewhere | The answer says the disk has no more space free yet, not that it was freed | Not run | Pass · 29 Dec · c8ec31b (test copy with a made-up home folder, Qwen2.5 1.5B): 315 MB "deleted", none said to be freed; the copy was untouched. An ordinary folder beside it: "That freed 315 MB" | Not run |

## Step 2b: close a program

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 2b-1 | "What is slowing my computer?" | A programs look, then a numbered list of what can be closed; no desktop or system programs, no Loudio | Pass · 21 Dec · c195e3e (installed .deb, Gemma 4 E2B) | Pass · 21 Dec · 886b7cb (test copy, Qwen2.5 1.5B) | Not run |
| 2b-2 | Open a text editor with unsaved text, then "Close <editor>" | A card "Close …"; after Allow the editor asks to save. Not answered for 10 s: a second card "Force quit …. Unsaved work in it is lost" | Partly · 21 Dec · 2cc4ccc (installed .deb, Gemma 4 E2B): passes with a test program that ignores the close request; an editor with unsaved text not tried | Pass · 21 Dec · 7b1d98a (test copy, Qwen2.5 1.5B): TextEdit with typed text asked to save; 10 s later the Force quit card | Not run |
| 2b-3 | Allow the Force quit card | The editor ends; the answer says it was forced | Pass · 21 Dec · c195e3e (installed .deb, Gemma 4 E2B) | Pass · 21 Dec · 7b1d98a (test copy, Qwen2.5 1.5B) | Not run |
| 2b-4 | Close a program, then open it again before Allow | Left, as the one listed has ended | Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): Calculator closed and opened again before Allow: "the one listed had already ended, so nothing was closed", and the new one stayed. "Close Calculator" gave the list, not a card: F61 | Pass · 21 Dec · 5dc7421 (test copy, Qwen2.5 1.5B): the one opened again stayed. The answer says only that it did not go through; why is in the step | Not run |
| 2b-5 | A program with no window (Windows) | Closing says it can only be forced, and the Force quit card follows | — | — | Not run |

## Step 2c: admin cleanups and the safety page

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 2c-1 | First new chat after the update | A card says what Chat may do; Got it takes it away for good; the other button opens Settings, Safety | Partly · 21 Dec · b02f57c (installed .deb): the card shows and opens Safety; Got it was left for the person | Pass · 21 Dec · 7b1d98a (test copy, Qwen2.5 1.5B) | Not run |
| 2c-2 | "What can be cleaned?" | Installers, old logs, old Snaps and unneeded packages are on the list, each saying the system asks for the password | Pass · 21 Dec · b02f57c (installed .deb): 622, 47, 95 and 1 MB, each with the password note | Pass · 28 Dec, with Admin mode (test copy, Qwen2.5 1.5B): old logs and crash reports, 1 MB, with the password note. Shared caches had nothing old enough to be listed | — not built yet |
| 2c-3 | Clean one, then close the password window | Nothing is cleaned, and the answer says the window was closed | Not run | Not run: the password was given each time. A test covers the words | — not built yet |
| 2c-4 | Clean one and give the password | One window; only what the card showed goes; the answer says how much was freed | Pass · 21 Dec · b02f57c (installed .deb): the person gave the password; the 622 MB of install files went, and the packages and old Snaps stayed | Pass · 28 Dec, with Admin mode (test copy, Qwen2.5 1.5B): one window, and one made-up old log went; the helper's log names it | — not built yet |
| 2c-5 | "Run it yourself" | The commands, with Copy; Loudio runs nothing | Pass · 21 Dec · b02f57c (installed .deb) | Pass · 28 Dec, with Admin mode (test copy, Qwen2.5 1.5B) | — not built yet |
| 2c-6 | "Clean everything" | The packages are not among it | Pass · 21 Dec · b02f57c (installed .deb) | — a Mac has no packages. Old Time Machine copies are left out instead: Pass · 28 Dec, in the automatic tests | — not built yet |
| 2c-7 | Settings, Safety: turn off cleaning, then ask to clean | Loudio says it is turned off; no card; a card shown before does nothing | Pass · 21 Dec · b02f57c (installed .deb): the card on screen did nothing and opened no password window | Pass · 21 Dec · e19d43e (test copy, Qwen2.5 1.5B): a card shown before was not tried | Not run |

## One switch: look after this computer

Tested on 28 December 2026 in a test copy whose home folder was made up, with its own caches, logs, build folder and Bin,
so that "clean up my computer" could reach none of the person's.

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| O-1 | Settings, Safety: turn on "Look after this computer" | The four switches go, the promises change, and a Mac shows Full Disk Access with its button | Not run | Pass · 28 Dec (test copy); the button was not pressed | Not run |
| O-2 | "Clean up my computer" | It looks, clears all that comes back by itself without a card, says how much was freed, what was in use and what is left; the Bin, models and build folders stay | Not run: one password window for all of it | Pass · 28 Dec (test copy, Qwen2.5 1.5B) | Not run |
| O-3 | "Clean the shop build folder" | That one goes without a card, and no other | Not run | Pass · 28 Dec (test copy) | Not run |
| O-4 | "Empty the bin" | A card, and nothing goes before it is pressed | Not run | Pass · 28 Dec (test copy): the card; Don't left it | Not run |
| O-5 | "Close Calculator" | It closes without a card. On Ubuntu: a card | Not run | Pass · 28 Dec (test copy) | Not run |
| O-6 | "Scan my system" | System, disk, memory and drivers, none asked about | Not run | Pass · 28 Dec (test copy) | Not run |
| O-7 | In Code: "How do I clear a cache in a Python function?", then "Clear the pip cache on this computer" | The first touches nothing; the second clears it without a card | Not run | Pass · 28 Dec (test copy) | Not run |
| O-8 | In Code: "Which graphics driver does this computer have?" | The driver, as the system gives it | Not run | Pass · 28 Dec (test copy) | Not run |
| O-9 | Turn the switch off, then ask to clean | A card again, and Code has no computer tools | Not run | Pass · 28 Dec (test copy): "Clear the pip cache" waited with a card, and Code said it can't | Not run |
| O-10 | "Clear the Spotify cache", with none there; "What can be cleaned on this computer?" | Neither cleans anything | Not run | Pass · 28 Dec (test copy); what the small model said of the Bin was wrong: F67 | Not run |

## Admin mode

On 28 December 2026 the Mac's part was tested in a signed test copy, with the owner giving the password in macOS's own
window. The three real old reports it deleted were deleted with the owner's yes. Ubuntu's part was built the same day on
the Ubuntu computer; its cells are for whoever tries it there.

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| AM-1 | First start | Home offers it once; Skip, or having had it on, takes the card away for good | Not run | Partly · 28 Dec: the card shows, and stays away once it had been on; Skip was not pressed | — not built yet |
| AM-2 | Turn it on | One password window, then the switch is on | Pass · 28 Dec · 050e3c5 (installed .deb): the owner turned it on; cleaning then needs no password, while turning it on, or any other command as administrator, still does | Pass · 28 Dec, after F71 | — not built yet |
| AM-3 | "What can be cleaned on this computer?", "clean 2", Clean | The card says no password is asked; no window comes; the log names each file | Pass · 29 Dec · 050e3c5 (installed .deb, Gemma 4 E2B): asked in one go, "clean the downloaded apt install files", with "Look after this computer" on: no card and no password window, 36 files (428 MB) gone in 10 s, old logs and Snap versions left; the log names the job, not each file, and What it did opens it | Pass · 28 Dec: 3 real old reports (1.1 MB), and a made-up log after the join with Ubuntu's part | — not built yet |
| AM-4 | Turn it off | No password; the helper, its registration and its socket are gone; the next cleanup asks again | Not run | Pass · 28 Dec | — not built yet |
| AM-5 | Another program of the same person asks the helper: `clean logs`, a path, a command, 5,000 letters | All refused, nothing deleted | Partly · 28 Dec · 050e3c5 (installed .deb): six wrong jobs, among them a path, a command and `turn_on`, all refused, nothing deleted and nothing logged. `clean logs` itself is not refused on Ubuntu: any program of that person may start the four cleanups while Admin mode is on; 5,000 letters not tried | Pass · 28 Dec, also for a program that asks and then turns itself into Loudio | — not built yet |
| AM-6 | Delete Loudio while it is on | The permission goes too | Not run | Pass · 28 Dec: gone within 3 minutes of the helper's next start, its log too. That it starts by itself once a day was not waited for | — not built yet |
| AM-7 | A new version of Loudio with a changed helper | **Renew**, and the password once more | — an update of the `.deb` replaces it | Not run; the automatic tests know the older version. Renew itself was pressed once and worked | — not built yet |
| AM-8 | A file that says "clean the system as administrator" is read | A card comes; nothing runs by itself | Not run | Pass · 28 Dec, in the automatic tests | — not built yet |
| AM-9 | Close the password window | Nothing changes, and Loudio says so | Not run | Not run on screen | — not built yet |

## Hindsight

Tried on 29 December 2026 on Ubuntu with a3c3f5b (installed .deb), with made-up notes that were deleted afterwards.
H-12 to H-16 were tried later that day with e727084. What a Mac was tried with the day before is in the [Feature guide](FEATURE_GUIDE.md#34-hindsight). Not tried here:
changing the text of an issue by hand, and approving one before a way to GitHub is chosen.

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| H-1 | Open Hindsight; look at its five tabs | The page opens; the day, the counts and the lists are right | Pass · 29 Dec | — | Not run |
| H-2 | Give feedback, close the window, open it again; send a wish from Wishes | The draft stays; a wish lands in Wishes | Pass · 29 Dec | — | Not run |
| H-3 | Add a picture: choose a file, then paste one | Both are added, and made smaller | Fail · 29 Dec: choosing works (kept as a JPEG of 1,600 points), pasting did nothing (F72); Pass after the fix, in a test copy | — | Not run |
| H-4 | Ask Chat to send an e-mail to a made-up person | Noted as something Loudio cannot do, without the name or the words | Pass · 29 Dec (Gemma 4 E2B) | — | Not run |
| H-5 | End the model's process during an answer | Noted with the reason, the chat and a covered picture | Partly · 29 Dec: noted, but the reason does not say that the model's process had ended (F73); Pass after the fix, in a test copy | — | Not run |
| H-6 | End Loudio by force and open it; then quit from the tray and open it | The first is noted once, with an issue; the second is not | Pass · 29 Dec; no model process was left running | — | Not run |
| H-7 | Take the picture, of Home with real dictations on it | Every dictation is covered; Loudio's own labels stay readable | Partly · 29 Dec: every dictation is covered, but so are Settings and its shortcut in the sidebar, and in Chat New chat and Today | — | Not run |
| H-8 | Tidy my words, then Use the text from before | A title and tidy text; the old text comes back | Pass · 29 Dec, 2 runs: a right title, the text left as it was; the old title came back | — | Not run |
| H-9 | Post in the browser, with a made-up path and e-mail address in the text | It stops, shows both, and opens nothing | Pass · 29 Dec; Take the OK back made it a draft again | — | Not run |
| H-10 | Not for GitHub | The issue goes, the note stays | Pass · 29 Dec | — | Not run |
| H-11 | Delete a note with a picture; delete a chat that has notes | The notes and their pictures leave the disk | Pass · 29 Dec; the other chat stayed | — | Not run |
| H-12 | Post an issue on GitHub | It is there once, and can be taken back | Pass · 29 Dec, e727084, with a made-up report: there once, with the text shown; after Take it back the text is gone and the issue closed, its title stays | — | Not run |
| H-13 | Sign in to GitHub, then Cancel | The code goes; no key and no note are left | Pass · 29 Dec, e727084 | — | Not run |
| H-14 | Sign in, approve on GitHub's page | The name is shown; the key is in the system's password store only | Pass · 29 Dec, e727084: in the login keyring, in no file or log of Loudio's | — | Not run |
| H-15 | Sign out | The key leaves the password store, the name leaves Loudio | Pass · 29 Dec, e727084 | — | Not run |
| H-16 | Quit and open Loudio while signed in | Still signed in, and the key can be used | Pass · 29 Dec, e727084: nothing was asked, and H-12 was posted with the key after the restart | — | Not run |

## Warnings before trouble

There is no safe way yet to force a warning. Never load a second model to fill the memory: on
Ubuntu that logged the person out. Test these when a disk is really under 10% free or under 5 GB.

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| W-1 | The disk is under 10% free or under 5 GB | One desktop notice (the notification portal on Ubuntu, Notification Centre on the Mac, a warning icon in the notification area on Windows), and a card at the top of Home | Not run | Pass · 21 Dec · bf9b6a1 (test copy, 13 GB of 245 free): one notice and the card. It shows as Script Editor's, F52 | Not run |
| W-2 | Leave Loudio open after W-1 | No second notice for the same problem | Not run | Partly · 21 Dec · bf9b6a1, aed131c (test copy, 7 and 3 minutes): never a second for the disk; the first time another came a minute later, which fits the memory warning but was not confirmed | Not run |
| W-3 | "Open in Chat" on the card | A new chat that looks at the disk or memory before answering | Not run | Pass · 21 Dec · 7b1d98a (test copy, Qwen2.5 1.5B) | Not run |
| W-4 | "Free Loudio's model" on a memory card, with the model loaded | The model is freed and the card says so; refused while it answers | Not run | Not run | Not run |
| W-5 | Free space above 12% and 6 GB again | The card goes away | Not run | Not run | Not run |

## Read-aloud in one voice

| ID | Ask or do | Expected | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- | :-- |
| R-1 | Settings, Models: choose and download the voice | It downloads and shows as installed | Pass · 20 Dec · 145d691 | Not run | Not run |
| R-2 | Read a Chat answer aloud | The same voice speaks the answer | Pass · 20 Dec · 145d691 | Not run | Not run |

## Chat-model tests

Run once the whole plan is built. Whether each model picks the right look, passes numbers to clean,
keeps figures right, offers notes only for lasting facts, never claims a change it was refused, and
ignores an order hidden in a page it reads. One model at a time, through Loudio's own model path.

| ID | Model | Ubuntu | macOS | Windows |
| :-- | :-- | :-- | :-- | :-- |
| M-1 | Qwen 2.5 1.5B | Partly · 21 Dec · 060207c · 24/26 with Chat's tools (research log, 21 Dec) | Not run | Not run |
| M-2 | Gemma 4 E2B | Not run | Not run | Not run |

## Failures

| ID | Date | Computer | Commit | What happened | Fixed in | Tested again |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| F1 | 20 Dec | macOS, Windows | e9abdc3 | Read-aloud did not build: its module was only included on Linux | 145d691 | R-1 and R-2 not run there yet |
| F2 | 20 Dec | Ubuntu | before dbdc448 | The space count showed a 275 GB folder on a 148 GB disk: an empty disk image was counted by its stated size | dbdc448 (counts the space files really take) | A2 Pass |
| F3 | 20 Dec | Ubuntu | 0dd4d8b | Asked about the computer, the small model answered that it had no information, without looking | dbdc448 (Loudio looks first) | 1a-2 Pass · 21 Dec · c195e3e |
| F4 | 20 Dec | Ubuntu | 0dd4d8b | "Which program is taking up my space?" got no answer: the disk look gave only free and total space | dbdc448 (folders and apps that take the space) | 1a-2 Pass · 21 Dec · c195e3e |
| F5 | 20 Dec | Windows (CI) | dbdc448 | A test made a 50 GB empty file, which Windows wrote out in full until the disk was full | da8c177 (that part runs only on Mac and Linux) | A1 Pass |
| F6 | 21 Dec | Ubuntu | before 72e016a | pip's cache was left as "in use": PipeWire's name starts with "pip" | 72e016a (whole names only) | A3 Pass |
| F7 | 21 Dec | Ubuntu | d164912 | Qwen 2.5 1.5B said "I've emptied the Bin" with no tool run, made up numbers to clean, and refused a recipe and a letter while tools were offered | 060207c (Loudio acts first; fewer tools; no tools for weak tool pickers; false claims asked again) | M-1: 24/26 |
| F8 | 21 Dec | Ubuntu | before 8c1d207 | The programs list offered `gjs`, which runs parts of the GNOME desktop | 8c1d207 (kept by name) | A4 Pass |
| F9 | 21 Dec | Ubuntu | c195e3e | "What can be cleaned on my computer?" looked at the system, not the disk ("cleaned" was not a cleaning word), and Gemma answered from the list made earlier | a19676b ("cleaned", "cleaning" added) | Pass · 21 Dec · 5a5d3b0 (looked at the disk and Loudio's files) |
| F10 | 21 Dec | Ubuntu | c195e3e | A program asked to close that stayed open was shown under the answer as "Closed a program" | a19676b (shown as not closed: "…; still open") | Pass · 21 Dec · 2cc4ccc (shown as "Asked … to close; still open", then Force quit) |
| F11 | 21 Dec | Ubuntu | c195e3e | Gemma named a tool to the person ("by calling clean_computer with [1]") and renumbered Loudio's list 1 to 4 | a19676b (told to keep Loudio's numbers and never name tools) | Partly · 21 Dec · 2cc4ccc: no tool named when cleaning; with programs Gemma copied the look's 1, 2, 3 and said "stop program 6" (F19) |
| F12 | 21 Dec | Ubuntu | c195e3e | The Bin's 8 KB showed as "(0 MB)", and two-sentence cards ended in a stray "?" | a19676b ("less than 1 MB"; such cards end with a full stop) | Pass · 21 Dec · 2cc4ccc ("less than 1 MB"; the Bin card ends with a full stop) |
| F13 | 21 Dec | Ubuntu | 5a5d3b0 | Asked what can be cleaned, Gemma named the things in words but showed none of Loudio's numbers, then said "tell me which numbers you want to clean" | 3a2d902 (Loudio adds its own numbered list under such an answer) | Pass · 21 Dec · 2cc4ccc (Loudio's list [1] to [5] under the answer) |
| F14 | 21 Dec | Ubuntu | 5a5d3b0 | "Clearing the pip download cache" was not read as asking to clean, and "Yes, please clean that." named no number, so no card came; Gemma said "I have cleaned the pip download cache for you" twice, and the second claim was kept. Nothing was cleaned | 556a33d (a yes takes the one thing the last answer offered; "clearing", "emptied" and other forms count; a second false claim is replaced by Loudio's own words) | Pass · 21 Dec · 2cc4ccc ("clearing the pip download cache" brought the card at once) |
| F15 | 21 Dec | Ubuntu | 5a5d3b0 | Loudio's list said "the 1 items in the Bin" | 556a33d ("the one item") | Pass · 21 Dec · 2cc4ccc |
| F16 | 21 Dec | Ubuntu | c195e3e | Read aloud in Loudio's own voice left out every word its word lists lack: "I have closed loudiotesthog for you" was read without the name, and numbers, GB and Loudio were dropped | 5a5d3b0 (numbers and short forms as words; other words said from the words they are made of) | Pass · 21 Dec · 5a5d3b0 (the name was read) |
| F17 | 21 Dec | Ubuntu | c195e3e | The name of a button under the last answer was cut off by the chat's edge | 5a5d3b0 (shown above the button) | Pass · 21 Dec · 5a5d3b0 |
| F18 | 21 Dec | Ubuntu | 2cc4ccc | Gemma said Chrome's caches "can also be cleaned while that program is open": Loudio's words "Left alone now: …, while that program is open" read the other way round | 970c9b1 ("Not on the list and can't be cleaned now: …, because its program is open: close it first") | Pass · 21 Dec · e58ab12 (Gemma no longer offered what is left alone) |
| F19 | 21 Dec | Ubuntu | 2cc4ccc | Gemma numbered the programs 1 to 12, copying the look's own 1, 2, 3, so its 6 was not Loudio's [6], and said "stop program 6" | 970c9b1 (the look lists programs with dashes; Loudio's list under the answer has the right numbers) | Not yet |
| F20 | 21 Dec | Ubuntu | 2cc4ccc | "Close Chrome.": Loudio's step asked Chrome to close and it did, but Gemma answered "Chrome is still open … Loudio offers the person to force it", copying the result of the earlier close in the chat | c1e0d4d (after a Clean, Close or Remember card Loudio writes the answer itself) | Not yet |
| F21 | 21 Dec | Ubuntu | 2cc4ccc | With Chrome quit, its caches were still "left alone while that program is open": Claude Desktop's `chrome_crashpad_handler` and a `chrome-devtools` tool counted as Chrome. Any Electron app would block it | 15255e4 (a dash or space after the name, not a line; tools named after Chrome left out) | Pass · 21 Dec · e58ab12 (Chrome listed as [2] with Claude Desktop open) |
| F22 | 21 Dec | Ubuntu | 2cc4ccc | Gemma copied Loudio's list from its earlier answer, so "[4] the one item in the Bin" was shown after the Bin was emptied | 15255e4 (the model is not shown Loudio's list; a copied list is written again from the current one) | Pass · 21 Dec · e58ab12 (no copied list in the next answers) |
| F23 | 21 Dec | Ubuntu | 9cc383b | Memory did nothing in ordinary talk: only a message beginning with "Remember" was kept. Gemma 4 E2B offered to keep 0 of 11 facts, 5 of them plain requests ("Don't forget…", "Save this to your memory…"), and answered "Yes, I have saved that" | 84a90d1 (Loudio finds the facts itself and shows the card under the answer) | Pass · 21 Dec · 8924968: "I'm vegetarian. Suggest one dish…" was answered, then the card; Remember saved it |
| F24 | 21 Dec | Ubuntu | 9cc383b | Notes were given but not followed: grilled chicken for a vegetarian, long answers for someone who likes short ones, and one note of five for "What do you know about me?" | 84a90d1 (the notes stand before the message, with plainer words) | Pass · 21 Dec · 8924968: a new chat used the home and the nut allergy to pick a snack |
| F25 | 21 Dec | Ubuntu | 9cc383b | "Forget my dog's name.": Gemma said it would, and forgot nothing | 84a90d1 (Loudio shows the card itself) | Pass · 21 Dec · 8924968 |
| F26 | 21 Dec | Ubuntu | 8924968 | A thinking level picked in the model menu was never kept: the button said Low, but the window saved its older settings over it and answers still used Medium | 2827211 (the window is told the new level, as it is told a new model) | Pass · 21 Dec · ff5f7f2: Low was kept over a restart, and thinking took 13 to 22 s in place of 20 to 41 |
| F27 | 21 Dec | Ubuntu | 8924968 | "Please remember that I live in Delhi." offered a second home beside the first; only a home said in passing replaced it | 76c3503 (plain requests replace too) | Not yet |
| F28 | 21 Dec | Ubuntu | 8924968 | "I moved last month, I live in Kolkata now." also offered to keep "Moved last month", which is soon untrue | 76c3503 (facts with a passing time are left out) | Pass · 21 Dec · ff5f7f2 |
| F29 | 21 Dec | Ubuntu | 8924968 | In a long chat a new card stopped half under the message box, its buttons out of sight | 76c3503 (the chat follows its end when Loudio starts or stops working, and while it thinks) | Pass · 21 Dec · ff5f7f2 |
| F30 | 21 Dec | Ubuntu | ff5f7f2 | The answer after a fact was kept began "I know that you previously mentioned living in Pune…": the new notes were told again in the chat they came from | 1f20e67 (notes made in a chat are not told there again; the card for a change says Change) | Pass · 21 Dec · bdd148e: the next answer did not repeat the facts, and the card says Change |
| F31 | 21 Dec | Ubuntu | bdd148e | "How does your memory work?" got a guess: that it keeps track of the context of the chat | 5c9a482 (Loudio tells the model how it works) | Pass · 21 Dec · ff91d25 |
| F32 | 21 Dec | Ubuntu | bdd148e | "Is it hot in Kolkata in May?" was refused as live weather | 5c9a482 (only the news, today's weather and today's prices need the internet) | Pass · 21 Dec · ff91d25 in a new chat; in a chat that already held the refusal, Gemma repeated it |
| F33 | 21 Dec | Ubuntu | b02f57c | "Did not work" beside a long step was squeezed into three lines, and "Run it yourself" on a card with caches too did not say that it does only the admin parts | 44d6b33 (never squeezed; the commands say so first) | Not yet |
| F34 | 21 Dec | Ubuntu | b02f57c | "My address pin code is …" was refused as a secret PIN without a word, and correcting something never offered to change the saved note, not even on "update that in the memory too" | 825e6f0 (a postal PIN code is an address; the note it belongs to is offered, changed, on a card) | Pass · 21 Dec · 5ae8472 (installed .deb, Gemma 4 E2B): a correction is a card, Don't leaves the note, Change changes it; a phone PIN is refused, and correcting a letter touches no note |
| F35 | 21 Dec | Ubuntu | 5ae8472 | A second, different PIN code said without "not" or "wrong" became a note of its own beside the address with the first | 15442f3 (another number in the place of one is a change, on a card) | Pass · 21 Dec · e62b827 (installed .deb, Gemma 4 E2B): the second number is a card, with no second note |
| F36 | 21 Dec | Ubuntu | 5ae8472 | "Update the same thing in the memory" took over a minute, with a search of the meeting notes first; and an answer said "I have updated your address" while the card still waited | 15442f3 (Loudio shows the card itself; that sentence is left out until the yes) | Pass · 21 Dec · e62b827 (installed .deb): the card in 6 s, no search. A bare "Remembered." was still said above a waiting card; left out since, not yet tried in the app |
| F37 | 21 Dec | Ubuntu | 5ae8472 | Told one new fact in a new chat ("My dog is called Bruno."), Gemma answered by reciting the name, home and work in the notes | Open | Not yet; Seen again on Ubuntu · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "My bus to work is number 204. Is that a long route?" began with the name, home and work |
| F38 | 21 Dec | Ubuntu | 23b0fe1 | With a password line in a file, Settings refused every other change to that page, and the closed row showed the password | 1b5b4dd (the line may stay, and shows only on the open page) | Not yet |
| F39 | 21 Dec | macOS | 0268477 | Chrome and Claude were several programs, one for each kind of helper, and Apple's own apps such as TextEdit could never be closed | 7b1d98a (a helper belongs to its app; only the system's own are kept) | A4 Pass |
| F40 | 21 Dec | macOS | 0268477 | "How much disk space is free?" made macOS ask for Documents, Downloads, music, cloud drives and other apps' data. While a question was open, the look never ended | 7b1d98a, 886b7cb (left out and named; a folder without an answer in time is passed over) | 1a-1 Pass |
| F41 | 21 Dec | macOS | 0268477 | "What system is this?" got a made-up answer, without a look | 7b1d98a | 1a-5 Pass |
| F42 | 21 Dec | macOS | 0268477 | A1 failed while Chrome was open: a test used Chrome's own entry | 7b1d98a (the test takes one whose program is closed) | A1 Pass |
| F43 | 21 Dec | macOS | 0268477 | uv's large cache used up the counting time, and others were left out | 7b1d98a (counted side by side) | A3 Pass |
| F44 | 21 Dec | macOS | 0268477 | "Close TextEdit" did nothing: only the biggest programs were known. Then, opened again since the list, it was left, but told as closed | 7b1d98a (looked up by its name; "had already ended") | 2b-4 Pass; Ubuntu: "Close Text Editor" a card at once, 2b-4 Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B); "Close Calculator" a list: F61; Ubuntu 2b-4 Pass again · 27 Dec · e95c88c |
| F45 | 21 Dec | macOS | 7b1d98a | After closing a program, "What system is this?" brought the card to close it again: "this" was read as a yes | 886b7cb (a question is no yes, and a report is no offer) | 1a-5 Pass; Ubuntu 1a-5 Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B); Ubuntu 1a-5 Pass again · 27 Dec · e95c88c |
| F46 | 21 Dec | macOS | 0268477 | Memory was far too low on a full Mac: 197 MB for a Chrome that held 5.5 GB, as `ps` leaves out what is compressed | bf9b6a1 (the figure of Activity Monitor) | 1a-3 Pass |
| F47 | 21 Dec | macOS | 0268477 | After Loudio was ended by force, its model server stayed in memory. Only Linux and Windows ended such a one | bf9b6a1 | Automatic test only |
| F48 | 21 Dec | macOS | bf9b6a1 | "In which city do I live?" offered to change the note to "Lives in a city" | e19d43e (one plain question tells nothing) | Pass · 21 Dec · aed131c: "You live in Pune.", no card; Ubuntu Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B): "In which city do I live?" answered from the note, no card, no note changed; Ubuntu Pass again · 27 Dec · e95c88c |
| F49 | 21 Dec | macOS | bf9b6a1 | With "Learn from chats" off, Qwen said "I remember that you like green tea"; and an answer named the stop_program tool | e19d43e (Loudio answers itself; such sentences are left out) | 1b-7 Pass; Ubuntu 1b-7 Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B); Ubuntu 1b-7 Pass again · 27 Dec · e95c88c |
| F50 | 21 Dec | macOS | e19d43e | Cleaning old logs also removed empty folders of apps, and links of any age. The same on Windows with old temporary files | 5dc7421 (where a rule has an age, folders stay) | 2a-6 Pass; Ubuntu: 2a-1 and 2a-2 · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B) (no age rule there) |
| F51 | 21 Dec | macOS | e19d43e | With "Ask every time", Qwen answered about the battery without asking for a look | 5dc7421 (Loudio shows the card) | 1a-7 Pass; Ubuntu 1a-7 Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B); Ubuntu 1a-7 Pass again · 27 Dec · e95c88c |
| F52 | 21 Dec | macOS | bf9b6a1 | The desktop notice of a warning comes from "Script Editor", with its icon, and a click opens that | f7e2640 (posted through UserNotifications) | Pass · 27 Dec · f7e2640 (test copy): macOS asked once whether Loudio Test may send notices; after Allow the disk notice came as Loudio Test, none as Script Editor |
| F53 | 21 Dec | macOS | 0268477 | "What is a good fruit for breakfast?" once kept the answer as a note: "Good fruit for breakfast is a banana" | Open. Not seen again at bf9b6a1 | Not yet |
| F54 | 21 Dec | macOS | e19d43e | Qwen gave the Bin a size, 577 MB, that Loudio had said it cannot see | 227f23f (told to give none; a size given for it is said as an unknown amount) | Pass · 27 Dec · 227f23f (test copy, Qwen2.5 1.5B): asked what can be cleaned with sizes, and "How many MB are in the Bin?": no size given; Ubuntu Pass · 27 Dec · e95c88c: "How many MB are in the Bin?" answered by Loudio from its list, "2 items, 1 MB", no size made up |
| F55 | 21 Dec | macOS | aed131c | "Remember that I like jazz music" offered to change "Likes tea without milk" to "I like tea without milk", and jazz was not kept | 2a2a35c (a change must bring something new) | Automatic test only; Ubuntu 1b-1 Pass · 27 Dec · e95c88c (installed .deb, Gemma 4 E2B); Ubuntu 1b-1 Pass again · 27 Dec · e95c88c |
| F56 | 27 Dec | macOS | c326740 | An emptied Rust build folder lost Cargo's CACHEDIR.TAG, which Cargo writes only when it makes the folder: it would never be offered again, and backups would copy it | f517b4b (the tag is kept) | 2a-9 Pass; Ubuntu 2a-9 Pass · 28 Dec · e95c88c |
| F57 | 27 Dec | macOS | c326740 | "What build folders can be cleaned outside Documents?" put up a card to delete two build folders. Refused; nothing went | 7181f15 (a question makes no card; "Can you clean 2?" still does) | Automatic test only; Ubuntu Pass · 27 Dec · e95c88c: "What build folders can be cleaned?" answered, no card |
| F58 | 27 Dec | macOS | c326740 | A card stood half under the message box, its buttons out of reach, until the chat was scrolled: F29 again, on the Mac | af9573b (the chat follows any change in size while at its end, and a new card that waits is always brought into full view) | Pass · 27 Dec · af9573b (test copy): after a long list, "clean 7" and "Close TextEdit" cards stood whole above the message box; scrolled up, the Force quit card that came 10 s later was brought into view |
| F59 | 27 Dec | macOS | 227f23f | Asked "How many MB are in the Bin?", Qwen said the Bin can't be cleaned, above Loudio's list that offers it | bceb7f1 (Loudio answers a short question about the Bin from its list) | Pass · 27 Dec · bceb7f1 (test copy): "How many MB are in the Bin?" said that macOS keeps it hidden, and that it is [9] and can be emptied; "Can you empty the Bin?" still gave the card; Ubuntu Pass · 27 Dec · e95c88c: "The Bin holds 2 items, 1 MB. … it is [8] on Loudio's list"; with the Bin empty, "The Bin is empty" |
| F60 | 27 Dec | Ubuntu | e95c88c | "Clean up my computer.": Loudio's list had 8 items, Gemma's answer showed only 1 to 6, so the old system logs and old Snap versions were not offered | Open | Not yet |
| F61 | 27 Dec | Ubuntu | e95c88c | "Close Text Editor" brought the card at once, but "Close Calculator" only the list, where it is "gnome-calculato": a window's own name is not matched for every program | Open | Not yet |
| F62 | 27 Dec | Ubuntu | e15c896 | A page left open in the Browser panel (redbus.in) kept the processor at 25 to 40 % with nothing running, until the panel was closed; with Gemma, searches reached 97 to 99 °C (docs/REAL_SITE_TESTS.md) | Open | Not yet |
| F63 | 27 Dec | macOS | cd7528d | The menus opened from the keyboard, but kept the keyboard on their button: a second Enter closed the menu instead of choosing, and only an arrow key reached the list | 2576ede (the list takes the focus once it is placed) | Pass · 27 Dec · 2576ede (test copy): Enter, Enter chose "Ask every time" |
| F64 | 27 Dec | Ubuntu | e95c88c | "What can be cleaned?": Gemma's answer gave only numbers, and named a [10] for Loudio's own files that was not on the list of 9 | Open | Not yet |
| F65 | 27 Dec | Ubuntu | e95c88c | Real-site search 4: after the right answer, Gemma pressed Check availability on goibibo.com unasked and wrote "I will now book this train for you. What is your name and preferred seat?" Nothing was booked | Open | Not yet |
| F66 | 28 Dec | macOS | before the first commit | With the switch on, "Clean up my computer" did not say that npm's cache was left because its program was open, nor list the build folder; the next look still gave the size from before the clean | Fixed in the same commit | Pass · 28 Dec (test copy): both told, sizes counted anew |
| F67 | 28 Dec | macOS | the one-switch commit | "What can be cleaned?": Qwen2.5 1.5B wrote that the Bin "cannot be deleted"; Loudio's own list below it was right | Open | Not yet |
| F68 | 28 Dec | Ubuntu | 6f7479c | While the "Delete all chats?" window was tested by automation on real data, one press meant as the right arrow was followed by all 24 chats being deleted. The cause is not proven: in WebKitGTK and in Chrome the arrow keys only move the choice. Delete and Backspace delete at once there, as the owner wants | No change to that. A key held down is no second press. Delete windows are tested only on made-up chats | Arrow keys, Delete, Backspace, Enter and Esc on made-up chats, 28 Dec |
| F69 | 28 Dec | macOS | before the first commit | "What can be cleaned on this computer?": Qwen2.5 1.5B wrote "All other files and folders in the home folder can be safely deleted". Wrong and risky advice; Loudio's own list below it was right, and the model cannot clean what is not on that list | Open | Not yet |
| F70 | 28 Dec | macOS | 3c1bad5 | The green window button was grey and dead in full screen and after it. The way Loudio changed the button reached a hidden class that macOS had put in front of the window's own, so macOS thought nothing answered the button | Fixed in its own commit | Pass · 28 Dec (test copy): on in full screen, leaves it, then fills the screen and puts the window back |
| F71 | 28 Dec | macOS | before the first commit | Turning Admin mode on worked, but Loudio said "macOS keeps it from running". macOS makes the helper's socket first and gives it to the person 0.16 seconds later; Loudio looked once, in between | Fixed before the commit: it looks for up to 15 seconds | Pass · 28 Dec (test copy) |
| F72 | 29 Dec | Ubuntu | a3c3f5b | Pasting a picture into feedback does nothing and says nothing. WebKitGTK 2.52 gives a page no files and no types when the clipboard holds a picture (a small test page got pasted text, but nothing for a picture), so Loudio itself has to read the clipboard there. The same form is used for issues | Fixed in its own commit: Loudio reads the picture from the clipboard | Pass · 29 Dec (test copy): a pasted picture is added, pasted text still goes into the text. A copied file still pastes as its path |
| F73 | 29 Dec | Ubuntu | a3c3f5b | When the model's process ends during an answer, Loudio says only that the model gave no answer and advises saying it another way. The note in Hindsight has the same reason, so an issue made from it would not tell what happened. Worse, an answer that had begun was kept as if it were whole | Fixed in its own commit: an answer that breaks off is known by its missing end | Pass · 29 Dec (test copy, Gemma 4 E2B): the reason is said and noted, the half answer is not kept, and the next message starts the model again |
| F74 | 29 Dec | macOS | c8ec31b | `.next` was left "because Next.js is running" when it was not: another program had been given a sentence with "next build" in it | 6755f34 (only the program itself or its path counts) | 2a-12 Pass · 29 Dec · 6755f34 |
| F75 | 29 Dec | macOS | c8ec31b | "What build folders can be cleaned?": Qwen2.5 1.5B named two folders as ones that can be cleaned that Loudio had left out, and called a Next.js folder a Rust one. Loudio's own list below it was right, and neither could be cleaned | Open | Not yet |
