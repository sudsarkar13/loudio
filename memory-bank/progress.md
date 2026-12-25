# Progress — Loudio

## What works

| Area | macOS | Ubuntu (GNOME) | Windows 11 |
| :-- | :-- | :-- | :-- |
| App window, History, file transcription | Works | Works | Works |
| Dictation and the Bar | Works | Works | Works |
| Learning from fixes, editing by voice | Works | Works, not in terminals | Built, untested |
| Notes for calls | Works | Built, untested | Works; real call untested |
| Call offer | Works | Works | Built, untested |
| One-click setup, updates | Works | Works | Works |

Chat and Code are built, and are alpha-only while the beta plan locks them. From `docs/FEATURES.md` as of alpha.10; the feature guide has the full table.

## What's left

- System and memory plan: remembering fixes and checks for known problems, admin cleanups on Mac and Windows, then commands, helpers and other apps.
- Rows marked "Not run" in `docs/SYSTEM_AND_MEMORY_TESTS.md`, mostly on Windows.
- Read-aloud voice: not yet tried on Mac or Windows.
- Android: see `docs/ANDROID_PLAN.md`.
- Own speech model: wanted, see `docs/LOUDIO_MODEL_PLAN.md`.
- Older plan files (`NOTETAKER_PLAN.md`, `STORE_DISTRIBUTION_PLAN.md`) still say nothing is built, although notes and the snap exist.

## Known issues

- **F37:** told one new fact in a new chat, Gemma recited the notes it already had.
- **F52, macOS:** the low memory or disk notice appears as Script Editor's.
- **F53, macOS:** a question's answer was once kept as a note; not seen again.
- **F54, macOS:** Qwen gave the Bin a size Loudio had said it cannot see.
- **F47, F55:** fixed, checked by automatic test only.
- **F19, F20, F27, F33, F38:** fixed, not yet retested in the app.
- **Open, Linux: `pw-dump` keeps running after Loudio closes.** Seen on 25 Dec 2026 on Ubuntu with 1.1.0-alpha.10: Loudio was gone, and its `pw-dump --monitor` was still there after 33 hours (about 6 MB). Each run of Loudio can leave another.
  - Cause: `start()` in `src-tauri/src/notes/linux_calls.rs` starts it to notice calls and keeps no handle to it, and the `RunEvent::Exit` handler in `src-tauri/src/lib.rs` does not stop it.
  - Fix: keep the child where a `stop()` can kill it, and call that from the exit handler beside `rewrite::stop_now()`. The loop in `start()` starts `pw-dump` again after `RETRY`, so `stop()` must also end the loop. The exit handler does not run after a crash; `PR_SET_PDEATHSIG` on the child would cover that.
  - Check: quit Loudio, then `pgrep -a pw-dump` prints nothing. Do the same after `kill -9` on Loudio.
