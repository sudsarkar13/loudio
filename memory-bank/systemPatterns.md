# System Patterns — Loudio

## Layout

- `app/` — Next.js routes only: the main window (`page.tsx`) and the Bar (`/bar`).
- `components/` — `home/` (shell, pages, settings), `work/` (Chat and Code), `bar/`, `readiness/` (setup), `transcription-studio/` (shared hooks).
- `components/TranscriptionStudio.tsx` — the composition root of the main window.
- `lib/` — helpers; `lib/tauri/` holds the typed bindings to the Rust commands.
- `src-tauri/src/` — the backend. `lib.rs` registers plugins and commands.
  - `dictation/` — held key, capture, typing, learning; one file per system where they differ.
  - `notes/` — call capture, speakers, summaries, import.
  - `work/` — Chat and Code: engine, files, memory, `computer.rs` (look), `clean.rs`, `sweep.rs`, `stop.rs`, `admin.rs`, `warn.rs`.
  - `browser/` — the browser beside a task.
  - `download/`, `rewrite/` — model downloads and the rewriting engine.
- `gnome-extension/` — draws the Bar on GNOME and reads the text field in use.

`components/` and `lib/` sit at the root, not under `app/`. There is no `src/` folder for the web code.

## Speech pipeline

Record while the key is held, cut at pauses when Auto Detect is on, `whisper-cli` with the Dictionary as a hint, apply learned fixes and drop silence and repeats, run the tone with `llama-server` and check it against the words, expand snippets, type at the cursor.

## Chat actions

- The model picks numbers from a list Loudio made; it never supplies a path, process id or admin command.
- Every change is a card. Allow does only what the card showed and checks each item again.
- "Always in this task" never covers system steps. Plan mode only looks.
- The switches in Settings, Safety are checked in `use_tool`, when a step is proposed and again at Allow.
- Plain requests ("how much space is free?", "remember that…", "empty the bin") are done by Loudio before the model reads them, so small models work.
- Memory is left out of any chat with the browser on.

Details: `docs/SYSTEM_AND_MEMORY_PLAN.md` and `docs/CLEANING_KNOWLEDGE.md`.

## Memory

- The text files in the `memory` folder of Loudio's data folder are the memory, one per topic; an edit in any editor counts from the next message.
- `memory.json` is the index beside them (numbers, dates, who made each line), needed for Undo. The files are written before it.
- Chat changes one line at a time, and Loudio's own code picks the topic.

## Build and release patterns

- The web side is a static export (`output: "export"`, `trailingSlash: true`).
- A version with `-` in it reads the beta update feed; stable reads `releases/latest`.
- The agent bridge (`agent_bridge.rs`) is compiled out of release builds, so check release builds too.
- macOS and Ubuntu packages carry `ffmpeg` and `whisper-cli` (`scripts/build-tools.sh`, `tauri.tools.conf.json`); tools the person installed are used first.
