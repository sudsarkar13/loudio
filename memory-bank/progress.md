# Progress — Loudio

## What works

- Core desktop app boots and runtime bootstrap messaging is wired.
- File and microphone transcription flows are implemented.
- Microphone recording can auto-trigger transcription when stopped.
- Transcript area is editable for manual correction.
- New finalized transcript chunks append below existing text with one empty-line separator (`\n\n`).
- Live partial transcription preview appears during processing and clears on completion.
- Auto-copy now copies the full merged transcript draft when enabled.
- Menu infrastructure is implemented with actionable items and keyboard shortcuts.
- Window menu includes compact mode check toggle.
- Compact/general mode switching and anchor movement are implemented.
- TypeScript/web/desktop production builds were passing after latest feature pass.

## Recent milestones

1. Transcript-editability and persistence pass
2. Incremental append behavior pass
3. Live preview pass
4. Auto-copy semantics pass
5. Compact mode menu integration pass
6. Compact minimize hardening pass
7. Capabilities security pass
8. Repository and pattern verification pass
9. **Premium first-run experience pass (current):**
   - added Rust `system_readiness` module + commands
   - added frontend `useSystemReadinessWizard` + readiness/drift components
   - readiness later moved into its own window (`components/readiness/`, `src-tauri/src/readiness_window.rs`)
   - removed in-app EULA gate; installer license dialog remains the single legal-acceptance surface
   - added `AboutPanel` for license visibility inside the app
   - both `yarn build` and `yarn tauri:build` pass clean with 0 warnings (resolved platform-specific `use tauri::Manager` warning via `#[cfg(target_os = "linux")]`)

## Open items

- Run interactive runtime verification for compact-mode minimizing:
  - Cmd+M in compact mode
  - Window → Minimize in compact mode
  - restore-from-Dock behavior
  - compact/general state continuity after restore
- If compact minimize still fails at runtime, add Rust-side minimize fallback command and wire menu/UI to fallback path.
- Resolve lint tooling mismatch (`yarn lint`/`next lint` currently failing with invalid project-directory resolution to `.../loudio/lint`).

## Known issues (latest)

- **Primary unresolved runtime check:** compact-mode minimize behavior remains unconfirmed in live interactive QA despite successful permission and API updates.
- **Confirmed tooling issue:** lint command currently unusable in this environment due to incorrect project-directory resolution (`.../loudio/lint`).
- **Open, Linux: `pw-dump` keeps running after Loudio closes.** Seen on 25 Dec 2026 on Ubuntu with 1.1.0-alpha.10: Loudio was gone, and its `pw-dump --monitor` was still there after 33 hours (about 6 MB). Each run of Loudio can leave another.
  - Cause: `start()` in `src-tauri/src/notes/linux_calls.rs` starts it to notice calls and keeps no handle to it, and the `RunEvent::Exit` handler in `src-tauri/src/lib.rs` does not stop it.
  - Fix: keep the child where a `stop()` can kill it, and call that from the exit handler beside `rewrite::stop_now()`. The loop in `start()` starts `pw-dump` again after `RETRY`, so `stop()` must also end the loop. The exit handler does not run after a crash; `PR_SET_PDEATHSIG` on the child would cover that.
  - Check: quit Loudio, then `pgrep -a pw-dump` prints nothing. Do the same after `kill -9` on Loudio.
