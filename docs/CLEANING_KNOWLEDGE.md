# What Loudio knows about cleaning a computer

Learned from about ten rounds of cleaning a real Mac by hand between September and December 2026, and from
[Xclense](https://github.com/sudsarkar13/xclense), the owner's own cleaning app (its `docs/macos-storage-reclaim.md`).
Read this before adding to the list in `src-tauri/src/work/sweep.rs`. How cleaning works in Chat is in
[SYSTEM_AND_MEMORY_PLAN.md](SYSTEM_AND_MEMORY_PLAN.md), step 2a.

## What may be on the list

All of it comes back by itself, by a download or a build. The program it belongs to has to be closed.

| What | Mac | Ubuntu | Windows | Usual size |
| :-- | :-- | :-- | :-- | :-- |
| Browser caches (Chrome, Edge, Brave, Firefox) | Yes | Yes | Yes | 1 to 5 GB |
| uv's download cache (Python) | Yes | Yes | Yes | 3 to 16 GB, back within days |
| Updates apps downloaded and already installed (`*.ShipIt`) | Yes | Not there | Not looked into | 1 to 2 GB |
| npm, Yarn, pip | Yes | Yes | Yes | 1 to 4 GB each |
| Rust's and Gradle's downloads | Yes | Yes | Yes | 0.4 to 3 GB |
| Go, Deno, CocoaPods, Homebrew, Xcode's build files | Yes | Go | Not yet | Under 1 GB, Xcode much more |
| VS Code's caches, old app logs | Yes | VS Code | VS Code | Under 1 GB |

## What is never on it

A test in `sweep.rs` fails if one of these gets onto the list.

| What | Why it looks like a cache | Why it is not |
| :-- | :-- | :-- |
| Docker's disk image | The biggest file on many computers | It can be the only copy of a database |
| `node_modules` | Can be installed again | A project does not start without it |
| `~/.npm/_npx` | It lies beside npm's cache | Programs run from it, such as the tools of an AI assistant |
| Model folders (`whisper`, `huggingface`) | They lie in `.cache` | Gigabytes someone chose and waited for |
| `~/.hermes` | React Native has a cache of that name | Another program of that name keeps the computer's `node` in it |
| pnpm's store | It is large | Projects share its files by links: cleaning it freed next to nothing |
| A browser's cookies, history, bookmarks, site storage | They lie beside its cache | Sign-ins and work are lost |
| Documents, Desktop, Downloads | Large | The person's own files |

## What fills a disk again

In the order it was seen: a Rust project's `target` folder (8 to 33 GB, back within four days), uv's cache, npm's and
Yarn's caches, a browser's cache. Cleaning them helps for a week, so look at these first the next time.

**The build folders of projects** were the biggest find in most rounds. Built on 27 December 2026 at the owner's word,
in `src-tauri/src/work/builds.rs`: Rust's `target` only with a valid `CACHEDIR.TAG` beside a `Cargo.toml`, and Next.js's
`.next` only beside `package.json` and a `next.config` file. Each has a card of its own, naming the project, and none is in
"clean everything". Left while it was built in the last 10 minutes, while `cargo` or `rustc` runs (Rust), while Next.js
runs (`.next`; Mac and Ubuntu, as Windows does not tell Loudio), while a program from it runs, or when git keeps a file
in it. `node_modules` is still never offered: a project does not start without it.

## Lessons

1. **Names lie.** Look at what is in a folder, and at what runs from it, before calling it a cache.
2. **Count what a file really takes.** Docker's image said 228 GB on a disk of 228 GB, and took 8.7 GB.
3. **What was deleted is not what was freed.** uv reported 11.8 GB, and the disk gained 1.2 GB: its files were shared.
   Chrome's old copies of itself said 8.7 GB and gave 1.5 GB.
4. **The Bin is on the same disk.** Moving things there frees nothing until it is emptied.
5. **An open program is a reason to wait, not to force.** Quitting a browser can lose its open tabs.
6. **A Mac asks for each folder.** Counting Documents, Desktop, Downloads or Music brings up a question for each, for
   something as small as "how much space is free". Other apps' containers ask too, and a cloud drive's folder both
   asks and can make macOS fetch files. Loudio leaves them out and says so. With Full Disk Access it counts all but
   the cloud drives. **While such a question is open, the program that looks is stopped**: count on a thread that
   nobody waits for longer than the time given.
7. **Count side by side.** A cache with hundreds of thousands of files left no time for the others.
8. **"Older than 30 days" means only that.** Cleaning old logs had also taken the empty folders of apps, and links
   of any age. Where a rule has an age, folders stay.
9. **Keep a cache's tag.** Cargo writes `target/CACHEDIR.TAG` only when it makes the folder. Emptied with the tag, the
   folder was never found again, and backups would have copied it.
10. **Say what a thing is before asking.** A folder once called "scratch files" held someone's work with an assistant.
11. **Ask git before a project's folder goes.** A file that git keeps is someone's work, wherever it lies. Where git
    cannot answer, leave the folder.
12. **A program can be at work without touching its files.** An idle Next.js server can write nothing for a long
    time and still need its `.next`. The time of the last change is not enough: look for the program too. It runs as `node`, so only
    its whole command line tells.
13. **Look at the disk again afterwards.** From 100 MB on, Loudio compares what it deleted with what the disk gained, and
    says both when they are far apart (lesson 3).

## The order of a clean

How a careful person does it, and where Loudio keeps each step. The steps are in its code, not in what the model is
told: a small model forgets a rule, and code does not.

| Step | Where |
| :-- | :-- |
| Only what the person named, or what comes back by itself | `clean.rs`, `to_clean_now` |
| Know what it is: on the list, or with a build's own mark | `sweep.rs`, `KNOWN`; `builds.rs`, `build_in` |
| Nobody's work is in it | `builds.rs`, `why_git` |
| Nothing uses it | `sweep.rs`, `is_running`; `builds.rs`, `why_not` |
| Say what goes, how much, and what is noticed afterwards | The card; `clean.rs`, `label` |
| Check it all again just before | `check_again` in both |
| Look at the result, and tell what stayed and why | `clean.rs`, `Cleaned::result` |

## Adding something

Know which program owns it, that it comes back by itself, and what the person notices afterwards. Give it the names of
the programs that use it. Look at its real size on a computer that has it (`cargo test --lib
shows_what_can_be_cleaned -- --ignored --nocapture`), and write the row above.
