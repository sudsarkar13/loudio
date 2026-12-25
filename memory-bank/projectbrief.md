# Project Brief — Loudio

## Project

Loudio is free, private dictation for the desktop, built with Tauri and Next.js. You speak in any app and the words are typed where the cursor is. Speech and language models run on your own computer: no account, nothing uploaded.

Around dictation it also records and summarizes calls, and has Chat and Code with local models.

Author: Sudeepta Sarkar. Licence: MIT. Repository: `github.com/sudsarkar13/loudio`.

## Core objectives

- Dictation into any app that is quick and types only what was said.
- Everything local. No third-party service, and the models need no internet.
- One-click setup, with nothing downloaded before the person presses the button.
- The same features, names and texts on macOS, Ubuntu and Windows. Layout may differ on Ubuntu.
- Every change Chat or Code makes to the computer or its files waits for an OK.

## Scope

- Dictation in any app, the Bar, tones, editing by voice, Dictionary and snippets.
- Notes for calls: recording, speaker labels, summaries.
- Chat (general chat, documents, memory, looking after the computer) and Code (tasks in opened folders, with a browser).
- History, models page, settings, self-updates.

The full list is in `docs/FEATURES.md`; how each works and its state per system is in `docs/FEATURE_GUIDE.md`.

## Platforms

| Platform | State |
| :-- | :-- |
| macOS (Apple Silicon, 13+) | Main platform, `.dmg` |
| Ubuntu (GNOME, Wayland) | `.deb` and snap |
| Windows 11 | Installer, alpha channel only |
| Android | Early experiment, older screen |

Intel Macs are not built for.
