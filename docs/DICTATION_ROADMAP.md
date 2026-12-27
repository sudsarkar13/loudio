# Loudio dictation roadmap

Date: 2026-12-01. Behaviour reference: `DICTATION_WORKFLOWS.md`.

**State, 27 December 2026: about 80% built.** Dictation into any app works on macOS, Ubuntu (GNOME
on Wayland) and Windows, with the Bar, tones, the Dictionary, snippets, History, updates from inside
the app, and the note-taker. Left: Android (a floating button only), FreeBSD, and the open points in
[FEATURE_GUIDE.md, section 30](FEATURE_GUIDE.md#30-what-does-not-work-yet). The phases below are
marked; "Where we are" is kept as it was on 1 December.

Keep this file out of the public repository unless you are happy to publish a
competitor analysis. Take feature ideas only: no Wispr code, UI text, prompts,
assets or naming. Wispr's terms may restrict inspecting the app; they were not
checked.

## Decided

- Free, and **strictly local**: no cloud processing, so no running cost.
- **Cross-platform from the start:** macOS, Windows, Linux, FreeBSD, Android.
- Wispr Flow's functionality, with our own design.
- Seamless in-app updates, as TourLedger does them.
- Stacked auto-copy in the studio stays. Cursor insertion pastes only the new
  segment.
- Recording while the window is hidden does not work today (owner's
  observation), so capture moves to native code.

## Where we are

| | |
| :-- | :-- |
| Released (v1.0.7) | macOS Apple silicon (dmg), Linux x86_64 (deb, snap) |
| Windows | **Never built or released.** No CI job, no Windows bundle target; a few Windows branches in the code, untested |
| Android, FreeBSD | Nothing |
| Dictation into other apps | None on any platform |

## Limits to plan around

1. **Same features, not identical behaviour everywhere.** Android and Wayland do
   not let an app control the system the way macOS and Windows do.
2. **Local is not automatically as good as cloud.** On this Mac, `small` turned
   "Supabase" into "superbase" and "um" into "arm" (one synthetic voice). Treat
   quality as something to measure per platform, not assume.
3. **Server features are out:** accounts, sync, teams, shared dictionaries,
   share links. They need hosting.
4. **Five platforms at once is the biggest schedule risk.** Design the core for
   all of them, but ship them in turn.

## Platform capability

From platform knowledge, not yet tested except where stated.

| | Hold-to-talk anywhere | Insert at cursor | Main constraint |
| :-- | :-- | :-- | :-- |
| macOS | Native event tap (**works**, experiment) | Posted Cmd+V (**works**, experiment) | Input Monitoring + Accessibility |
| Windows | Low-level keyboard hook | Simulated Ctrl+V | Cannot type into elevated apps |
| Linux X11 | Yes | Yes | Varies by desktop |
| Linux Wayland | Only where the desktop offers a shortcut portal | Restricted | May need a manual paste |
| FreeBSD | As X11 | As X11 | Community-maintained toolkit; experimental |
| Android | No global hotkey: needs our own keyboard (or an overlay button) | Keyboard commits text | A native Kotlin keyboard, a separate piece of work |

## Architecture

```text
UI (Tauri + Next.js)
Shared Rust core: capture · speech engine · text cleanup · dictionary · history
Platform adapters: hotkey · insert · overlay · permissions · updater
```

- **Speech engine in-process** (whisper.cpp linked, for example `whisper-rs`)
  instead of starting `whisper-cli`. The model stays loaded, users no longer
  install `whisper-cli`, and Android needs this anyway.
- **Native capture** (`cpal`), which also removes the need for `ffmpeg` for
  microphone audio. File transcription still needs a decoder.
- **Translation needs a decision:** it runs on Python with torch, which cannot go
  to Android and is heavy to set up on Windows. Replace the runtime or keep
  translation desktop-only.

TourLedger's `crates/core` split is a good precedent.

## Size

| | Now |
| :-- | :-- |
| Loudio dmg / deb / snap | 9 MB / 7 MB / 84 MB |
| Loudio installed on macOS | 21 MB |
| Plus `small` model, downloaded later | 465 MB |
| Plus translation model, optional | about 3 or 7 GiB |
| Wispr Flow installed on this Mac | 613 MB |

Loudio's installer is small because the engine and models are not in it.
Bundling the engine will grow it, and a local app holds the model on disk, so do
not advertise "much smaller" without counting the model.

## Updates

TourLedger (read from its repository): checks shortly after opening and daily
while open, downloads by itself except on metered connections, installs only when
asked. Desktop uses Tauri's updater; Android uses its own `Updater.kt` (size and
SHA-256 check, then the system package installer).

Loudio already has the signed Tauri updater, but only checks when the System
Readiness window is used. To match:

- Automatic check on launch and daily, with a setting to turn it off.
- Background download; install on request, never during recording.
- Update status visible in the main window.
- Android: port the TourLedger approach. Needs one permanent signing keystore.
  This suits GitHub downloads; app stores handle updates themselves.
- Snap and Flatpak keep using their stores.
- macOS: confirm Accessibility survives an update (experiment B).

## Phases

| # | Work | Done when | State, 27 Dec 2026 |
| :-- | :-- | :-- | :-- |
| 0 | Run experiments in `spikes/dictation/` | macOS core loop passed on 2026-12-01 (1.6 to 2.1 s release to paste). Still open: permissions across an update, Windows, Linux | **Done.** Permissions now survive updates on the Mac (self-signed certificate, v1.0.7) |
| 1 | Windows CI build; automatic updates | A Windows installer runs on a real PC; desktop installs update themselves | **Done.** Windows installer from v1.1.0-alpha.8; updates from inside the app on all three |
| 2 | Shared core: native capture, in-process engine, VAD | The studio works on macOS, Windows, Linux with nothing extra to install except the model | **Done.** One-click setup from v1.1.0-alpha.9: whisper.cpp and FFmpeg come with Loudio, only a model is downloaded |
| 3 | Dictation on macOS and Windows: hotkey states, insert, overlay, menu bar/tray, paste-last | Hold, speak, release inserts only the new text with the window closed | **Done.** Hold and hands-free, the Bar, tray, on macOS and Windows |
| 4 | Text features: cleanup levels (rules first), dictionary, snippets, history retry | Works on both | **Done.** Also learning from fixes and editing selected text by voice; some only built, untested on Windows |
| 5 | Linux X11, then Wayland with stated limits | Tested on Ubuntu | **Done.** Works on GNOME 50 (Wayland), with the GNOME extension for the cursor's text |
| 6 | Android: app, keyboard, updater | Tested on a real phone | **Partly.** A floating button transcribes on a phone; the real-microphone test, app screens and updater are not done; the keyboard was dropped. See `ANDROID_PLAN.md` |
| 7 | Local LLM features (rewrite, style, voice commands), if hardware allows | Latency and memory measured first | **Done.** Tones Clearer and Shorter, editing by voice and summaries with a local rewriting model |
| 8 | FreeBSD (experimental), meeting notetaker | Separate decisions | **Half.** The note-taker is built (`NOTETAKER_PLAN.md`); FreeBSD not started |

Phase 1 comes early so Windows stops drifting and testers receive later fixes.

Phase 1 status, 2026-12-01: automatic updates and a Windows CI job are written
but uncommitted; neither has run in a packaged app. Two Unix-only calls that
stopped Windows compiling are fixed. Still open: run the CI job, test the
installer on a real PC (including how whisper-cli gets installed there), then
add Windows to `release.yml` and `compose-latest-json.sh`.

## 2026-12-02: direction and state

- Android uses an accessibility service with a floating button (owner's choice
  over a keyboard). First version works on an emulator; see `ANDROID.md`.
- Test macOS and Android now; Linux and Windows fixes follow in later builds.
- Next release is a beta; name not yet chosen.
- UI: follow Wispr Flow's structure and flows with our own visuals, icons,
  wording and name. Waiting on reference video or screenshots.
- Keep the existing updater key and macOS certificate. Replacing either breaks
  updates or permissions for installed copies. Android needs a new keystore.
- Beta needs, before release: explicit Android `versionCode` (it ignores
  `-beta.N`), and a beta update channel (`releases/latest` skips prereleases).

## Needed from the owner

- Run the experiments (they need your permissions and your voice).
- Access to a real Windows PC and an Android phone; CI cannot test microphones,
  hotkeys or pasting.
- Android: our own keyboard (recommended) or an overlay button?
- Translation on mobile: required or desktop-only?

## Competition

Free, offline, open-source dictation apps already exist (Handy, VoiceInk,
OpenWhispr, from a web search; not tried). Possible edges: Hindi, Bengali and
mixed-language dictation, Android plus desktop, and file transcription and
translation in one app. None is validated.
