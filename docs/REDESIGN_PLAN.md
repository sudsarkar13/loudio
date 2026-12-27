# Redesign plan: desktop first, then Android

Date: 2026-12-02.

**State, 27 December 2026: about 60% built.** The desktop phases D0 to D5 are done and released
(macOS, Ubuntu, Windows; v1.1.0-alpha.1 to alpha.10). On Android only the floating button exists,
from 2 December, and a first clickable mock-up of the redesigned app (`docs/mockups/android.html`,
round button agreed). Phases are marked in section 5; the design text above them is kept as agreed.

"The reference app" is Wispr Flow. We copy its structure and flows, not its look:
visuals, icons, sounds, wording and names are our own. Keep this file out of the
public repository unless you want the analysis published.

Design source: none came with the request. Screens below are agreed in words,
from the reference app's installed code and text (see `DICTATION_WORKFLOWS.md`).
**No screenshots or video of it have been seen.** Layout, spacing, colour and
motion are therefore open until you share references.

## 1. Principles

- Local only: no account, no analytics, no network except model downloads and
  update checks.
- Nothing in today's studio is removed. File transcription, stacked auto-copy,
  translation and history become a section of the new app.
- One shared engine for every platform; thin per-platform adapters.
- Every smart step has a simpler fallback. A failure never loses what was said.

## 2. What each cloud step becomes

| The reference app, in its cloud | Loudio, on the device | Cost or limit |
| :-- | :-- | :-- |
| Speech to text on a large server model | whisper.cpp in the app; model chosen by hardware; vocabulary hint | Measured on a Mac with 8 GB: 1.6 to 2.1 s with `small`. Android emulator, `base`: 3.8 s for 9.5 s of speech |
| A second AI pass: fillers, punctuation, grammar, tone | Level 1: rules, instant. Level 2: optional small local language model | Level 2 **unmeasured**. About 1 to 2 GB to download, needs free memory. Falls back to Level 1 on timeout |
| Context: app, text near the cursor, words read from the screen, file names | App category, optional text before the cursor, the dictionary. No screenshots, no screen reading | Names in code and chat are slightly less accurate |
| Language detection | Whisper's own, limited to the languages you choose | Mixed-language speech is weaker |
| Retry, fallback servers | Not needed. The fallback is the raw transcript | |
| Sync, teams, sharing, plans, word limits | Out. Free, so no limits | |
| History with audio kept 14 days | Local database and audio files, retention setting | |
| Meeting notes | Later; a separate project | |

## 3. Desktop redesign

### 3.1 How the app lives

- A tray or menu-bar app that is also a normal app. **Decided 2026-12-02:** keep
  the Dock icon by default, closing Home keeps dictation running, and a setting
  "Hide Dock icon" (off by default) switches to menu-bar only. The reference app
  has the same switches ("Show app in dock", "Launch app at login", "Show bar at
  all times"), which confirms the pattern.
- Four surfaces: **Bar** (overlay), **Home** (main window), **Setup** (first run
  and permissions, grown from System Readiness), **tray menu**.

### 3.2 Bar: the overlay

Tree, in reading order:

```
Bar window                      small, transparent, never takes focus, above other windows
  pill                          idle: a quiet dot, listening: live level bars,
                                hands-free: level bars plus a lock mark, working: slow pulse
    cancel mark                 only while recording
  message line                  appears briefly: "Pasted", "Press the paste-last key",
                                "No sound from the microphone", "Model missing"
```

States: hidden, idle, preparing, listening (hold), listening (hands-free),
working, done, error. Sits near the bottom of the screen under the cursor and can
be dragged. Clicks pass through everywhere except the pill. Sounds are our own:
start, stop, lock, done.

Not yet decided: whether the idle dot is always shown or only when asked.

### 3.3 Home: the main window

```
Home window
  sidebar                       navigation: Home, Dictionary, Snippets, Tone, Rewrite,
                                Studio, Settings; update notice at the bottom
  content area
    Home
      greeting + counters       words this week, streak (local, optional)
      shortcut hint card        "Hold <key> to dictate anywhere"
      recent dictations list    each row: text, app, time, [copy] [play] [retry] [undo cleanup]
      empty state               first run: a "try it" card
    Dictionary                  list + add; each row: word, optional "replace with"; star
    Snippets                    list + add; each row: spoken trigger, expansion
    Tone                        cleanup level (4 choices with a before/after example),
                                tone per kind of app: messages, work, email, other
    Rewrite                     saved prompts; run on selected text with a shortcut
    Studio                      today's screen: files, microphone, transcript, stacking
    Settings                    Shortcuts, Microphone, Language, Models, Privacy and
                                data, Updates, System (readiness), About
```

Pieces to reuse from the project: `card`, `section-title`, `pill`, `btn` variants,
`toggle-row`, `settings-group-label`, `top-strip`, the update banner. New pieces
needed (sidebar, list row, level picker, shortcut recorder) are a question for you
before they are built.

States each section still needs drawn: empty, loading, failed.

### 3.4 Setup

```
Setup window
  step list                     Welcome, Permissions, Microphone test, Language,
                                Speech model, Shortcut, Try it, Tone
  step content
  footer                        Back, Continue
```

Permissions on macOS: Microphone, Input Monitoring, Accessibility. The window
checks each one, explains why, opens the right page, and restarts the app when
macOS requires it. This replaces the by-hand steps we needed in the experiment.
"Speech model" picks a default from the machine's memory and downloads it with
progress.

### 3.5 Keys and gestures

| Input | Result |
| :-- | :-- |
| Hold the key | Record until released |
| Double-tap | Hands-free; tap again to finish |
| Triple-tap or Esc | Cancel |
| Very short press, or another key pressed | Ignored |
| Paste-last key | Pastes the last result again |
| Rewrite key | Runs the chosen Rewrite on the selected text |

Default key: `Fn` on macOS (needs a native event tap; works in the experiment).
Windows and Linux need another default; it must be configurable everywhere.

### 3.6 The text pipeline

1. Record (native, not in the web view), open the microphone the moment the key
   goes down.
2. Trim silence.
3. Transcribe, with the dictionary as a hint.
4. Clean, by the level chosen: **Exact**, **Light** (rules), **Medium** and
   **High** (local language model). Rules cover fillers, spoken punctuation and
   "new line".
5. Expand snippets.
6. Insert at the cursor; keep the text and offer paste-last if that fails.
7. Save to history. Later: watch the edit for 60 seconds and offer corrections.

Context taken: the frontmost app's category; optionally the text before the cursor
(under 500 characters, never stored).

### 3.7 Data

Local SQLite: history (raw text, cleaned text, app, language, duration, speed,
status), dictionary, snippets, rewrites. Recordings stay as files; retention is a
setting. Existing `settings.json` keeps working.

### 3.8 Shape of the code

- A core library: recording, engine, cleanup, history, models, and the state
  machine for keys. Pure and tested.
- Per-platform adapters: hotkey, insert, overlay, permissions.
- Window routes for Bar, Home, Setup; each with its own permission file.
- The current studio code moves under Home, not rewritten.

### 3.9 Our names

| Reference app | Ours (proposal) |
| :-- | :-- |
| Flow Bar | Bar |
| Hub | Home |
| Polish, Transform | Rewrite |
| Instruct | Commands (later) |
| Style | Tone |
| Scratchpad | Notepad (later) |

## 4. Android redesign

### 4.1 Surfaces

1. **The floating button** (built, first version works on an emulator).
2. **The app**: Home with recent dictations, Dictionary, Snippets, Tone, Studio
   (microphone only), Settings, Setup.
3. **A keyboard** (not built): see 4.4.

### 4.2 The floating button

```
button (overlay)               idle blue, recording red with level ring, working grey
  cancel zone                  appears while held; slide into it to cancel
  tap-hold / tap               hold to talk; double-tap to lock hands-free
  message toast                short
```

Changes from today: draggable and remembers its place, hides itself during
screen sharing and on password fields, a cancel gesture, a hands-free mode,
levels while recording, and a foreground notification while recording.

### 4.3 The app

```
Home screen
  setup checklist card         service on, microphone allowed, model downloaded,
                               battery setting; each with a button that opens the right page
  recent dictations list
  bottom navigation            Home, Dictionary, Snippets, Tone, Settings
  Studio                       under Settings or a menu, not a tab
```

Setup walks through the Android-only hurdles: Accessibility, "Allow restricted
settings" for hand-installed apps, microphone, ignoring battery limits.

### 4.4 Accessibility service or keyboard

| | Accessibility button | Keyboard |
| :-- | :-- | :-- |
| Works in any app, over any keyboard | Yes | Only when selected |
| Microphone while another app is in front | **Unproven on a real phone** | Reliable: a visible keyboard is allowed to record |
| Hand-installed setup friction | "Restricted settings" step | Plain "enable keyboard" |
| Google Play | Restricted; needs a justification | Normal |
| Reads or edits existing text | Yes | Yes, in the field it serves |

Recommendation: keep the button as the primary experience you asked for, test it on
a real phone this week, and build the keyboard as the fallback if the microphone
is blocked or if Play distribution matters.

### 4.5 Limits on a phone

- Models: `tiny` or `base` by default, `small` on phones with 8 GB or more.
- No local rewrite model at first: rules only.
- Long speech is transcribed in pieces at pauses so the first words appear early.
- Battery and heat: only record while the button is held or locked.
- Updates: the TourLedger installer approach, with a new signing key.

## 5. Phases

### Desktop

| # | Work | Done when | State, 27 Dec 2026 |
| :-- | :-- | :-- | :-- |
| D0 | Split the code into a core and adapters; add the key state machine with tests | Existing app behaves as before; tests pass | **Done.** `src-tauri/src/dictation/`: `machine.rs` and `hold.rs` with tests, one adapter per system |
| D1 | Native recording, hotkey, paste, Bar, tray (macOS) | With Home closed, hold the key and the text appears | **Done** |
| D2 | Home shell, history database, Setup | Recent list, retry, copy; first run completes without manual steps | **Done.** One-click setup from v1.1.0-alpha.9 |
| D3 | Cleanup levels Exact and Light, snippets, dictionary | Fillers and "new line" handled; rules tested | **Done.** Also learning from fixes |
| D4 | Tone and the local language model (if measured as workable) | Medium level inside a stated time on a stated machine | **Done.** Tones Clearer and Shorter with a local rewriting model |
| D5 | Windows, then Linux | Each tested on a real machine | **Done**, Linux first: Ubuntu 26.04 (GNOME 50, Wayland), then Windows 11 from v1.1.0-alpha.8 |

### Android

| # | Work | Done when | State, 27 Dec 2026 |
| :-- | :-- | :-- | :-- |
| A0 | Real-phone test of the button and microphone (the owner has a spare phone for debugging) | Decision on keyboard | **Not done.** Transcription ran on the phone with a test clip on 2 December; the real microphone through the button is still untried |
| A1 | Setup checklist, draggable button, cancel and hands-free | Tested on a phone | Not started |
| A2 | App redesign: Home, Dictionary, Snippets, Tone | Shares the desktop's data model | **Started:** mock-up 1, round button agreed; the rest waits for the owner's verdict |
| A3 | Keyboard: **dropped** by the owner (2026-12-02: button alone). Revisit only if the real-phone test shows the button cannot record | Typed into three different apps | Dropped |
| A4 | Release signing and in-app updates | Installed beta updates itself | Not started |

## 6. Risks

- **A local rewrite model may not fit** on an 8 GB machine next to the speech
  model. Unmeasured. A low free-memory reading on the owner's busy Mac is not
  evidence; measure on a quiet machine before promising it. Level 1 must stand
  on its own. Owner: a problem for later.
- **A non-focus-stealing overlay is hard on macOS with Tauri.** The owner is open
  to changing the architecture. Options, to be discussed:
  A) Tauri window with native panel settings written in Rust;
  B) a small separate native helper (Swift) for the key, paste and Bar, with
  Tauri for Home, as the reference app does;
  C) a fully native macOS app.
  Lean: try A in one test build, move to B if the Bar steals focus or flickers.
  The experiment already showed key and paste work from Rust.
- **Hold-`Fn` is macOS only** and conflicts with the reference app, the emoji
  picker, and external keyboards.
- **Rewriting four things at once.** Phases keep the app releasable at each step.
- **Look-alike risk.** Same structure is fine; same artwork, wording or names is
  not.
- **Android accessibility rules**: the service reads the screen's focused field,
  so it needs a privacy review before any release.

## 7. Decisions

Answered 2026-12-02: Android uses the button alone. Measure the local rewrite
model first (needs a download, awaiting approval). Names: use the proposals in
3.9 unless changed. macOS Dock behaviour and the source of references: open, see
the owner's questions.

Original list:

1. The names in 3.9, or your own.
2. ~~Menu-bar only on macOS or a normal app as well?~~ Decided: normal app plus a "Hide Dock icon" setting.
3. The local rewrite model: measure it first (small download), or leave it out of
   the first redesigned release?
4. Android: stay with the button, or plan the keyboard in the same release?
5. References: a screen recording from your phone, screenshots of the Mac app, or
   permission for me to look at its settings pages on your screen.

## 8. Measured: a small local rewrite model (2026-12-02)

Model: Qwen2.5 1.5B Instruct, 4-bit (1.04 GB), run with `llama-cli`'s engine on
the owner's MacBook (Apple silicon, 8 GB), with other apps open. Wall times vary
with how busy the machine is.

| Measure | Result |
| :-- | :-- |
| Loading the model | **3 to 42 s** (12 s typical); reading the file dominated. It has to be loaded once and kept, or loaded ahead of time |
| Reading the text in | 0.3 to 0.65 s for a short dictation |
| Writing the result | 31 to 45 word pieces (tokens) per second: 0.2 s for a sentence, 1 to 2.5 s for a paragraph |
| Memory | About 0.9 to 1.7 GB for this model alone. Together with the speech model: not measured |
| Added delay per dictation | Roughly 1 to 3 s on top of the 1.6 to 2.1 s for speech to text |

Quality, English, with realistic input (Whisper's output is already punctuated):

| Task | Result |
| :-- | :-- |
| Light clean-up: fillers, repeats, "no wait" correction, punctuation | Good: "Hey Sam, the meeting is on Wednesday at 3 p.m. Can you bring the slides and the budget numbers from last quarter? Thanks." |
| Medium rewrite: clearer and shorter | Good, keeps the facts; slightly changes the speaker's voice |
| Dictation that contains an instruction ("write me a poem...") | **Fails.** It obeyed and wrote a poem, in two prompts, once running on for hundreds of words |
| Hindi | **Weak.** Left the filler and the repeated word in place |

What this means:

- It is fast enough and small enough to offer as an **optional** download, off by
  default, English first.
- **Guards are mandatory**: cap the output length, accept the result only if it
  stays close to the input (word overlap and length), time out after a few
  seconds, and otherwise paste the rules-only text. A prompt alone did not stop it
  obeying dictated instructions.
- The rules level has to carry Hindi and Bengali until a better model is tested.
- Not tested: the 3 billion parameter version (1.96 GB), joint memory with the
  speech model, a quiet machine, long dictations.
- The model file is in the session's scratch folder and can be deleted.

## 9. Reference notes: the Mac app on screen (2026-12-02)

Looked at version 1.6.1689 on the owner's Mac, with the owner's permission. Only
navigation was clicked; the Home page was left alone. Structure only; no artwork,
wording or personal entries are recorded here.

Window: left sidebar plus one content card. Sidebar items, in order: Home,
Notetaker, Insights, Dictionary, Snippets, Style, Transforms, Scratchpad; then a
setup checklist card (for the meeting notes feature); then Invite your team, Get
a free month, Settings (with an attention badge), Help. Top bar: sidebar toggle,
an upgrade button, theme, notifications, account.

| Page | Structure |
| :-- | :-- |
| Dictionary | Title, Import and Add new buttons; tabs All, Personal, Shared with team; search, sort and refresh icons; a dismissible intro banner with example words; a plain list of rows. A row is a word, or "heard -> replacement" |
| Snippets | Same layout as Dictionary. Intro banner shows three spoken trigger -> text examples; rows read "trigger -> text" |
| Style | Tabs: Personal messages, Work messages, Email, Other, Auto cleanup (marked Beta). An intro card with a Start now button until set up |
| Transforms (Beta) | Opt-in switch and a hint for the "view changes" shortcut; intro banner; "Auto apply after dictation" with a transform picker and a switch; "My transforms" cards, each with a keyboard shortcut (Option+1, Option+2), a name and a one-line description; a "Create your own" card |
| Scratchpad (Beta) | "Add to the bar" switch and a shortcut field; intro banner; Recents list with search, add and refresh; empty state "No notes found" |
| Settings | A window over the page. Left list: General, System, Notetaker, Vibe coding, Connectors, MCP; then Account, Team, Plans and Billing, Data and Privacy. Shows the app version |
| Settings > General | Shortcuts ("Hold fn and speak" is the default), Microphone, My languages, App language, Theme, Zoom |
| Settings > System | Launch app at login; Show bar at all times; Show app in dock; Dictation and notification sounds; Mute all audio while dictating |
| Settings > Data and Privacy | Improve the model for everyone (off); Dictation cloud storage (**on by default**, stores transcripts and audio on their servers); Context awareness (on); Show your public information (on) |
| The bar | A separate small window (120 by 72 px) near the bottom of the screen; idle it is a thin grey dash |

Patterns worth copying: intro banner on every list page with example rows and a
dismiss button; an empty page that explains itself; tabs by kind of app for Style;
shortcuts shown as key chips; "beta" labels on newer features; one-line switches
with a short explanation.

Patterns to do differently: no upgrade, referral or team prompts; privacy
defaults are the opposite (everything local, nothing on).

Not seen: the bar while recording, Home with content, Insights, Notetaker,
Setup screens, sounds. A short screen recording would cover the bar and Setup.

## 10. Measured on a real phone (2026-12-02)

POCO M2 Pro (Android 12, MIUI 14, 5.7 GB of RAM, two fast cores and six slow
ones), debug build, 9.5 second test clip.

| Setting | Time |
| :-- | :-- |
| First build, `base` | 19 s |
| With dot-product and half-precision instructions on | 8.9 s |
| Same, threads 1 / 2 / 3 / 6 / 8 | 13.4 / 7.2-8.4 / 9.8-11.5 / 9.1-10.6 / 8.3-24.8 s |
| Automatic thread choice (the 2 fast cores), `base` | 7.6 to 8.0 s |
| Same, `tiny` | 3.2 to 3.6 s (less accurate) |
| Emulator on a MacBook, `base` | 3.8 s |

Lessons: never use all cores on a phone with mixed cores; build for the processor
features phones really have, and refuse politely on one without them; `base` is
about 0.8 times real time here, so a 4 second dictation waits about 3 s, and
`tiny` is the faster choice for older phones.

## 11. More rewrite-model results (2026-12-02)

| Test | Result |
| :-- | :-- |
| Safeguard (reject if too long or too different from the input) | Rejected both runaway poems; accepted the good clean-ups and rewrites |
| Long dictation, 237 words in | 83 words out in about 3.5 s, **but it kept "Tuesday" and dropped the spoken correction to "Wednesday"**: the model can change facts. Needs a one-click undo to the original |
| Kept loaded, short clean-up | about 1.1 s; a paragraph about 2.1 s |
| Memory | The speech model `small` peaked at 674 MB. The 1.5B model showed only 146 MB resident because its weights are mapped, so the real figure is about its file size plus working memory (1.1 to 1.3 GB). Free memory stayed at 30 percent with both |

### 3 billion parameter model (Qwen2.5 3B Instruct, 4-bit, 2.1 GB)

Same prompts, same Mac, busy machine (28 to 53 percent memory free).

| Test | Result |
| :-- | :-- |
| Light clean-up, short | Good, but reworded "Can you bring" to "Please bring" |
| Rewrite, medium length | Good |
| Long dictation with "Tuesday, no wait, Wednesday" | **Correct**: used Wednesday. The 1.5B model got this wrong |
| Dictation containing "write me a poem" | **Still obeyed**, and answered in Chinese. The safeguard must stay |
| Hindi | **Garbled** |
| Speed | 11 to 21 pieces per second, about half the 1.5B model. A long dictation took about 8 s to rewrite once loaded |
| Loading | 20 to 90 s from disk on this machine |
| Memory | About 1.2 to 1.9 GB resident in most runs, once 3 GB |

Every run began with one or two garbled characters, on the processor alone as well
as with the graphics chip. The text after them was fine, and the 1.5B model did
not do it. The cause is not known; it could be how the test program prints the
first piece. It has to be checked in the real integration before relying on it.

Conclusion: the 1.5B model is the default; the 3B model is a possible optional
"better" download for English, at twice the size and half the speed, and it
still needs the safeguard and an undo. Hindi and Bengali stay with the rules
level for now.
