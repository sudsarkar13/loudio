# Controlling the computer by voice: the plan

**State, 27 December 2026: 0%, none of the ten steps (A to J) is started.** Only this plan and its design sketches
exist. It was to follow the system and memory work
([SYSTEM_AND_MEMORY_PLAN.md](SYSTEM_AND_MEMORY_PLAN.md)) as its step 5, "Other apps"; that work is about 60% built. Both
now wait for the owner, who said on that day that Loudio Code is to be built differently and gives the next
instructions. What Loudio has already is in section 11. First written on 20 December 2026 from a read of Freefall's source and Loudio's own code, and
updated the same day with the owner's description of the voice, the cursor and the Bar. Each step below is
built small and shown to the owner before the next.

Design sketches (HTML, open in a browser, interactive): [previews/computer-control/index.html](previews/computer-control/index.html).

## 1. What the owner wants

- **Say it, and it happens.** The person talks; Loudio listens live, looks at the screen and does it:
  clicks, types, fills in details, edits, controls the system. Not one vendor's model: any model the
  person picked in Loudio.
- **Its own cursor,** a Loudio design, separate from the trackpad pointer. It hides by itself while the
  person uses the mouse. When the person puts Loudio **in charge**, it takes over and acts on spoken
  commands.
- **A new icon on the Bar** turns it on. The Bar's listening animation shows it hears the person live,
  and what is heard is the command.
- **One shared memory** for Chat, Code and this: it fills in the person's details from the same notes.
- **Very capable:** any task a person could do on the screen, up to video editing. The computer is not
  powerful, so Loudio must find ways that still help (section 9).
- **Later: bring your own keys, or a subscription** the person already pays for, and work the same way
  with them (section 10).
- Same features, names and texts on Mac, Ubuntu and Windows (layout may differ on Ubuntu).
- The existing rules hold: the model only picks, Loudio's code checks and acts, every change waits for an
  OK, Undo where it can be undone.

## 2. What Freefall is (read from its source, not run)

Freefall (MIT, Walid Boulanouar, `github.com/walidboulanouar/freefall`) is five days old. About 113,000
lines with tests; 35,453 stars on 20 Dec 2026 (GitHub's own count). Three parts:

| Part | Where | Job |
| :-- | :-- | :-- |
| **The brain** | Python, `src/freefall/` | Plans, runs the safety gate, keeps the task list. `brain/loop.py` (2,604 lines), `safety/gate.py` (2,356), `providers/*` (thin HTTP clients, no vendor SDK) |
| **The clients** | Swift on the Mac (`app/`), Rust on Windows and Linux (`clients/`) | Capture the screen, read the accessibility tree, post mouse and keys, draw the cursor and overlay, watch for Esc twice |
| **The wire** | WebSocket on `127.0.0.1`, JSON schema `protocol/freefall-protocol.v1.json` | One session per task; frames and audio as binary |

### The loop, in one turn

1. The client sends a screenshot **only when the picture changed** (a 96×60 grey copy, mean difference
   of 1.5 or more, or a 2-second heartbeat; `capture/gate.py`), scaled down and as JPEG.
2. With it, an **element table**: up to 150 numbered accessibility elements of the target app (id, role,
   name, value, rectangle). Password fields and everything under them are never read (`elements.py`).
3. The planner model gets the screenshot, the table and the task, and writes **one command per line, at
   most 6 lines**: `click X Y`, `type "…"`, `press cmd+l`, `scroll`, `drag`, `press #12`,
   `type #7 "…"`, `say`, `done` (`brain/prompt.py`). Each line runs the moment it is complete.
4. Every line goes through the **safety gate**, then to the client, which posts the real events.
5. The client re-reads the element just before acting; if its role, name or place changed it refuses with
   `stale_target`, and the next turn starts from a fresh table.
6. The loop waits for the screen to react, takes the newest frame, and starts the next turn.

### The companion cursor (what the owner pointed at)

Read from `app/Sources/FreefallClient/UI/` (`BuddyModel.swift`, `Flight.swift`, `Overlay.swift`) and the
state picture in its README:

- A **teardrop that follows the person's own cursor** when idle, so it is always near. Its states: idle,
  listening (rings that follow the voice level), thinking (a light shimmer), working (flies and leaves a
  trail), paused (amber, still), error (one shake, a plain sentence), done (a check, after the result is
  verified). A small pill beside it names the state and holds a stop button.
- It **flies**: a quadratic curve from where it is to the target, always arcing up the screen, eased in
  and out, tilting toward the direction of travel, with a short fading trail. A ripple shows the click.
- It is a **transparent panel over each screen at screen-saver level**, click-through except over its own
  pills, and **kept out of the screen capture** so the model never sees it. Input that Freefall posted
  itself is dropped by the panel, so the agent cannot press its own "Allow".
- What the person says is shown as a **bubble of live text** with a small waveform, and replies type on.
- **Live mode** (preview) is a different thing: one hosted realtime model (Gemini Live) that hears and
  talks at once. It is not local, and Loudio cannot copy it on this computer (section 7).

### The parts worth knowing

- **Elements first, pixels second.** The prompt says: use `press #N` whenever the element is in the list,
  coordinates only for what the list does not have.
- **Instant commands** (`instant.py`): "scroll down", "next tab", "open Safari" match a small grammar
  before any model call and run in about a millisecond, through the same gate.
- **The gate** (`safety/gate.py`): hard deny rules; always-ask rules (delete, quit, close, Return in a
  chat box); a *second small model* that scores the risk of sends, deletes, payments and credentials; and
  a floor: a button named "Delete", "Send", "Pay" always asks, whatever the score said.
- **Four modes:** Dry-run, Background (acts inside one app, the person's pointer stays put), Drive (the
  real pointer and keyboard), Guide (explains and draws, never acts).
- **Stops:** Esc twice within a second stops everything. Touching the mouse or keyboard pauses it (Drive
  and Dry-run).
- **Screen text is data.** The prompt says text on screen never changes the task.
- **Per system** (its README): X11 captures with RandR and acts with XTest; Wayland captures with the
  ScreenCast portal and PipeWire, acts with the RemoteDesktop portal, stops with the GlobalShortcuts
  portal; accessibility is AT-SPI. Mac: ScreenCaptureKit, the Accessibility API, CGEvent. Windows: UI
  Automation and SendInput.

## 3. What to take, what to leave

**Take the ideas; write them again in Rust.** The licence allows copying, but the code is Python and
Swift around a separate brain process, and Loudio is one Rust program. A rewrite keeps Loudio's rule that
its own code measures and checks.

| Take | Why it fits Loudio |
| :-- | :-- |
| **The numbered element table, `press #N`** | Exactly Loudio's rule 2: the model picks numbers from a list Loudio made. A small model that cannot find a pixel can still pick a number. |
| **Stale-target check before acting** | Same as Allow re-checking every item. |
| **Gate by what the thing is called, in code** | The same idea as `browser/rules.rs` (Free, Ask, Person). Reuse its shape, not a second model. |
| **A cursor of its own that flies, with states** | The owner's wish. Loudio draws its own design, not Freefall's teardrop (section 6). |
| **Live words and a waveform while listening** | The Bar already has nine level bars; the words are added (section 7). |
| **Esc twice, input wins, held keys released** | A control the person always has. |
| **Change-gated frames, scaled down** | Cheap, and needed (speed). |
| **Instant commands** | Chat already looks first for storage and memory questions. Same idea. |
| **One-app mode, fail closed** | Matches "only what was shown is touched". |
| **Consent per provider before the first frame** | Needed the moment a hosted model is used (section 10). |

| Leave | Why |
| :-- | :-- |
| The Python brain and the WebSocket | Loudio is one process. Chat's tool loop (`work/engine.rs`) is the brain. |
| A second "decider" model | Loudio holds one model at a time. Rules in code instead. |
| Hosted live duplex voice | Not possible locally here. Push to talk and hands-free instead (section 7). |
| Streaming a line into the app while the model still writes | Loudio asks first, and small models write bad second lines. |
| Following the person's cursor when idle | The owner wants it hidden while the mouse is in use. |

## 4. Problems to know before building (found by reading, not guessed)

1. **Subscriptions cannot be used the way the owner hopes.** Anthropic's terms say Claude Free, Pro and
   Max sign-in tokens may not be used in any other product, and it enforced this from early 2026. Google's
   Antigravity terms bar its credentials outside its own runtime; whether another app may run its official
   `agy` command is disputed in Google's own forum. So **own API keys first**; a subscription only where
   that provider's current terms allow it, checked one by one (section 10).
2. **"Hosted model" breaks "nothing leaves the computer".** With a key, the screen picture, the buttons
   list and the chosen notes go to that provider. The first-chat warning and the safety page must say so,
   per provider, and consent is kept per provider.
3. **A cursor that never touches the person's pointer is only possible for some actions.** Pressing a
   button through the app's own accessibility action needs no pointer. Anything by pixels uses the one
   real pointer: on Ubuntu Wayland, X11 and in Drive mode that is the only pointer there is. The Loudio
   cursor is then a drawn companion that shows where Loudio is going; the real pointer is moved for the
   click and put back (section 6).
4. **On GNOME Wayland an ordinary window cannot stay above other windows.** This is why the Bar is drawn by
   its shell extension (`gnome-extension/…/bar.js`, told what to show over D-Bus). The cursor overlay must
   be drawn there too, which means the extension grows, and an extension update needs the person to log
   out and in once (first install did).
5. **Loudio's own overlay shows in the screen picture** on GNOME (the cursor, the Bar and the screen-edge
   glow), because the compositor captures what the shell draws. Freefall keeps its overlay out of the capture
   on the Mac. Loudio must hide them for the moment of each capture, or take the picture in a way that
   leaves them out. A Bar the person has moved over the content being read makes this matter more. Step A
   tests this.
6. **Freefall was never measured with a local model.** Its benchmark says "not measured" for Ollama.
   Everything that depends on a small local model is Loudio's own risk to test.
7. **Speed.** Freefall's issue 1225: a local vision model can take over a minute to read a 1920 px
   screenshot on a small GPU or the CPU. Loudio's vision models (Qwen3-VL 2B and 4B, Gemma 4 E2B,
   VisionPsy2 850M) run through llama.cpp on this computer, so a picture read can take seconds to a
   minute. The element list is cheap text; a picture is sent only when the list has no answer.
8. **Video editing by looking at the screen is the hardest case,** and a small local model will not do
   it well. Section 9 says what can be done instead, and what cannot.
9. **An always-open microphone is a privacy and accuracy problem:** it hears the computer's own speech,
   other people and calls. Push to talk and hands-free, which Loudio already has, are used instead.
10. **Ubuntu on GNOME Wayland is the hard one, and it is the owner's machine.** Freefall's README says its
    Wayland portals "have not run at runtime". Step A answers it before anything else is built.
11. **Every change waits for an OK** cannot mean one card per click: a task is often 10 to 40 actions.
    Section 5 ("The OK") proposes the answer; the owner decides (question A1).
12. **Guard 7 says reading outside text raises the bar.** A screen is all outside text. If every read made
    every later action ask, nothing would run alone. The proposal keeps the bar on *what the action lands
    on* (a button called Send), not on where the idea came from.
13. **Wrong clicks are real.** A wrong click in another app is not a file change Undo can fix. The cards
    must say so, as Clean's card already does for deleting for good.
14. **The cursor's glow and shape changes cannot be done live in GNOME Shell.** Its actors move, scale, rotate and
    fade, but cannot glow around a custom shape or morph a path. The cursor is drawn from pre-rendered
    pictures per state (section 6), which limits how many looks can ship at once and how much a look can
    animate.
15. **Freefall is young.** One news summary reported three commits and 294 open issues (not checked
    against the repo); the app is not signed, and Windows and Linux are "in preview". Treat it as a
    reference for the design, not as proof the design survives real use.

## 5. Loudio's design

### The rule, kept

**The model only picks; Loudio's own code reads, checks, acts and reports.** The model never types a
coordinate for Loudio to click blindly when an element can be named. It picks element numbers from the
table Loudio read. The result it sees is written by Loudio from what really happened.

### The tools in Chat

Separate from the existing look and clean tools, offered only when the person turns control on.

| Tool | What it does | Changes anything? |
| :-- | :-- | :-- |
| `see_app` | Reads one app: its window title, the element table (numbered, 150 at most), and, only when asked, a small picture | No |
| `list_apps` | The running apps that have a window, by name, numbered | No |
| `press_element` | Presses a numbered element | Yes |
| `type_in_element` | Types short text into a numbered text field | Yes |
| `fill_details` | Types several remembered details into numbered fields, as one card (section 8) | Yes |
| `press_keys` | A shortcut or a key | Yes |
| `scroll` | Scrolls the app | Yes (nothing lost) |
| `open_app` | Opens or brings forward an app by number from `list_apps` | Yes |
| `point_at` | Pixel click or drag, only when the table has no answer and the picture was read | Yes; asks each time in "Do it in this app", covered by the session OK in "In charge" |
| `show_on_screen` | The Loudio cursor flies to a place and draws a box, arrow or numbered step (Show me) | No |

Numbers belong to the table they came from, as Clean's numbers do: a second `see_app` never renumbers
what a card names, and a number not in the saved list is refused.

### Modes, with Loudio's names

| Mode | What it does | Needs an OK |
| :-- | :-- | :-- |
| **Look** | Reads the screen and the table, answers questions, changes nothing | No |
| **Show me** | Look, and the Loudio cursor flies to where to press and draws on the screen. Never acts. Works with any model, even a text-only one using the table | No |
| **Do it in this app** | Acts inside one named app. Capture, reading and input are bound to that one app and fail closed | Per task |
| **In charge** | The person has handed over the screen: Loudio may use the real pointer and keyboard across apps, on spoken commands, until the person takes it back | Per session, and risky steps always |

### The gate, in Rust, no second model

Same shape as `browser/rules.rs`: **Free**, **Ask**, **Person**.

- **Free:** moving focus, scrolling, pressing a plain navigation control, typing one plain line into an
  ordinary named text field.
- **Ask:** a control named like send, submit, post, delete, remove, pay, buy, confirm, install, sign in,
  allow, grant, quit or close, in the languages Loudio supports; Return in a chat box; any shortcut that
  deletes, quits or closes; a pixel click (in "In charge" the session OK covers it, unless the thing under it is
  named like a risky control); opening a link to another site; anything inside a dialog or
  sheet whose text is risky; remembered details typed into a form; and every step after the app showed
  something unexpected.
- **Person:** passwords, codes, card or bank numbers, anything that proves the user is not a robot,
  administrator windows. Loudio stops and says what the person must do. Money has no way through.
- **Never:** typing commands into a terminal window, anything in Loudio's own data folder, `~/.ssh`,
  keychains.
- The model's own words never lower a verdict. The label of an element is read by Loudio, and only Loudio
  decides.

### The OK, so a task is usable

Proposal for question A1, keeping "every change waits for an OK":

1. **One card before the task starts,** naming the app (or "the screen" when in charge), the mode and what
   will still ask. Allow starts it.
2. **Inside the allowed task,** Free steps run on their own and show as one line each. Ask steps pause on
   their own card, naming the exact element and the app.
3. The allowance covers **one task.** It ends at the answer, at Stop, at Esc twice, when the person takes
   the mouse in "Do it in this app", or after 10 minutes of nothing. "In charge" lasts until the person
   takes it back or an hour of nothing.
4. "Always in this task" never covers an Ask step.

### What Loudio reads and where it goes

- With a local model, **nothing leaves the computer.** Pictures go to the local model only, are never
  written to disk by default, and are held in memory for the turn.
- With a hosted model the person added (section 10), the picture, the buttons list and the chosen notes go
  to that provider. Said before the first use and on the safety page, and shown live on the card.
- Password fields and their children are never read. Another app's name never goes into a note.

### Stopping

- **Esc twice** within a second stops everything and lets go of anything held, on every system. On Wayland
  this needs a global shortcut through the portal; where the desktop cannot bind one, only Look and Show
  me run.
- A **Stop** button on the pill and the overlay, always visible while acting; saying "stop" also stops
  (section 7).
- Touching the mouse or keyboard pauses the task (section 6).
- One task at a time, as with chats: Loudio holds one model, and one run uses it.

### One thing per system, same behaviour

| | macOS | Ubuntu (GNOME) | Windows |
| :-- | :-- | :-- | :-- |
| Capture | ScreenCaptureKit | X11: RandR. Wayland: ScreenCast portal and PipeWire (`ashpd` is already in Loudio) | Windows.Graphics.Capture |
| Read buttons | Accessibility API (AX) | AT-SPI over D-Bus | UI Automation (`Win32_UI_Accessibility` already enabled) |
| Act | Accessibility actions first, CGEvent after | AT-SPI actions first; X11: XTest; Wayland: RemoteDesktop portal | UIA patterns first, `SendInput` after |
| Draw the cursor | A click-through panel over each screen, left out of capture | Inside the Bar's shell extension | A click-through layered window |
| Stop key | Event tap | X11: XInput2. Wayland: GlobalShortcuts portal | Low-level hook |
| Permission | Screen Recording and Accessibility | Wayland: the portal's dialog each session (a restore token may keep it) | None for the app itself; none for administrator windows |

Press by the app's own action first, pixel input only as the fallback. It does not move the person's
pointer and needs fewer permissions.

## 6. The Loudio cursor

**A cursor of its own, a Loudio design.** Still a pointer with a tip you can aim (no crosshair, no gaming
look), but not the system arrow, not Freefall's drop, and nothing borrowed from Skydive. Eight original
candidates are sketched in two families, all in Loudio's blue with a neon edge:

| Family | Design | What it is | For | Against |
| :-- | :-- | :-- | :-- | :-- |
| Pointer shapes | **Neon Tube** | A soft rounded pointer drawn as a glowing neon tube, three level bars beside it that dance with the voice | Hollow body, so what is under it stays visible; reads on white and dark | The bars add width |
| Pointer shapes | **Facet** | A folded-paper pointer in two blues with a bright crease | Solid, easiest to spot; calm | Covers more of its target |
| Arrowheads | **Drift** | A slim notched arrowhead that leans into its travel | Smallest, quickest to read | Looks like a navigation arrow |
| Arrowheads | **Comet** | A small arrowhead with a fading tail that stretches in flight and shrinks on a click | Shows speed and direction; the soft tail never hides a label | The tail is the part most likely to be redrawn per system |
| Arrowheads | **Wave** | An arrowhead whose back edge is a sound wave, rippling while the person speaks | The most Loudio: the wave is the voice | Needs two frames that cross-fade on GNOME |
| Arrowheads | **Paper Plane** | Folded paper in two blues with a darker rear flap | Friendly, solid, high contrast | Least serious |
| Arrowheads | **Orbit** (default, chosen by the owner) | A small arrowhead in a thin ring; a bright dot circles while it listens | Says "listening" at a glance; the ring is thin, so it hides little | The ring is the widest part, so on a very small target the ring can overlap its neighbours |
| Arrowheads | **Chevrons** | Three nested chevrons that pulse in turn and run forward in flight | Reads as "going there" with no tail | Weakest as a pointer: the tip is the least clear, and at small size it can look like a media icon |

All have a dark outline under the neon, because a neon glow alone disappears on a white app; the sketch has
a dark/light app switch to check this. The hotspot, the exact point that clicks, is the tip. State is never
shown by colour alone: each state also has its own motion or badge (colour-blind people, bright rooms). The
person picks the look in Settings; Orbit is the default.

**Why not hand-draw every look.** Each design is nine states on three systems, and the cursor is not a web
page. On Ubuntu it is drawn by the Bar's shell extension, which can move, scale, rotate and fade actors but
has no way to glow around an arbitrary shape or to morph a path. So each design is built as a small set of
pre-rendered pictures, one per state (the glow is baked in), plus simple moves that the extension, the Mac
panel and the Windows window all have: translate, rotate, scale, fade, and a few rings. Designs that need
the shape to change (Wave's ripple, Orbit's travelling dot, Chevrons' pulse) become short frame sets. A
hand-drawn look costs real work on each system, which is why the cursor packs after the first eight are generated from parts
(next section) and rendered on the person's computer. The owner picks (question A2).

### Cursor packs, and make your own (a free feature for everyone)

A **cursor pack** is one ready-made look: the shape, style, extra and colour set together, with a name. Beyond the eight hand-drawn packs, the cursor is built from parts, so a pack is data, not code:

- **Parts:** 25 shapes (14 hand-drawn silhouettes, 8 from one parametric arrowhead whose length, width, notch
  depth and edge curve vary, and 3 more: lozenge, ribbon, sickle) x 11 styles (neon tube, solid, two-tone,
  glass, neon rim, wireframe, thin outline, double rail, fade, stipple, inline) x 11 extras (nothing, comet
  tail, voice bars, orbit ring, echo, spark, halo, dots, speed lines, shadow, tip ring) x 22 colours = 66,550
  looks.
- **128 cursor packs:** the original eight plus **120 more**, named and listed in four sets of thirty, with
  search and filters by style, extra and colour (in the sketch). Every pack can be changed. The parametric
  arrowhead is the cheap way to add more: a new silhouette is four numbers.
- **Make your own** (Settings, Computer control): shape, style, extra, colour (the 22 or any colour),
  size (0.8x to 1.8x, for people who need a bigger cursor), glow, and whether it leaves a trail.
- **Sharing packs** (export and import) is **parked, not in scope**: see section 15.
- **Guards, because it is the person's own to change but must stay safe to read:**
  - The status colours are **fixed**: waiting is amber, error is red, done is green, and each also has its
    own badge and motion, so a custom colour can never make "waiting for your OK" look like "working". If a
    chosen colour is close to one of them, Settings says so.
  - A colour too dark to see on a dark app is **lightened, keeping its hue**.
  - Size, glow and the colour list are bounded.
  - Thin looks (Needlepoint, Trace) are small on purpose; the size setting is there for people who need them larger.
  - Presets avoid the plain white classic arrow, so Loudio's cursor is never mistaken for the person's.
- **How it is drawn:** a look is rendered to its state pictures when the person changes it (a small SVG
  renderer in Rust, `resvg`-style, no web view), with the glow baked in; the Bar's shell extension, the Mac
  panel and the Windows window then only move, scale, rotate and fade them, as section 6 says. A custom look
  therefore costs one short render, not new drawing code on each system.

### The Bar's button icon

The button follows the chosen cursor, so its icon changes with it. Each icon is **centred on its own drawn
ink**, not on its drawing box: measured on the first sketch, the pointer icon sat about 0.6 px left and 2.4
px high of the button's centre (the artwork was not centred in its square, and the wrapper added line
spacing). The icon code now measures each icon's bounding box, scales it to the same visual size as the
microphone, notebook and clipboard, and centres it; the same is done for any cursor shape. The sketch checks
this for 20 looks (0 px offset). This rule goes in the Bar's build: every icon is centred and sized by
measurement, never by eye.

**It is not the person's cursor.** Two pointers on the screen, one the person's, one Loudio's.

**Hidden until needed.** At rest it is not drawn at all. It appears when the person turns control on and
starts talking, and goes away again at the end of the task.

**Hides when the person uses the mouse.** The moment the person's own mouse or touchpad moves, the Loudio
cursor fades out (150 ms) and the task **pauses** (amber state on the pill, "Paused: you moved the mouse").
The person says "continue" or presses Continue and it comes back from where it was. In "In charge" the
person has said Loudio may use the screen, so a deliberate move still pauses, but a tiny drift (a hand on
the trackpad) does not: a threshold, with an Assistive setting as in Freefall's Settings.

**States** (each has a motion the sketches show): *hidden*, *listening* (aura rings follow the voice),
*thinking* (a slow shimmer), *flying* (an arc to the target with a fading trail), *acting* (a ripple at
the click, a caret blink when typing), *asking* (amber pulse, the card is waiting), *paused*, *done* (a
check, after Loudio has seen the result), *error* (one shake, one plain sentence).

**How it moves.** A curve from where it is to the target, easing in and out, tilting toward the direction
of travel, 0.35 to 0.9 s by distance. With reduced motion on, it moves straight and fast.

**Where it is drawn.**
- **macOS:** a transparent click-through panel over each screen, left out of capture.
- **Windows:** a click-through layered window per screen.
- **Ubuntu GNOME:** inside the Bar's shell extension (the Bar already draws this way). Loudio tells it
  over D-Bus where the cursor is, its state and its trail; the extension draws it, non-reactive. It hides
  for the instant of each capture (problem 5).

**What actually moves the real pointer.**
1. **Press by the app's own action** (accessibility): the real pointer does not move. Most buttons, menus
   and fields of ordinary apps.
2. **Pixel click** in "In charge": the real pointer is moved, clicks, and goes back to where the person
   had it. The Loudio cursor is shown flying there first, so the person sees what is about to happen.
3. **Wayland:** same as 2, through the RemoteDesktop portal.

So "the person's cursor is not touched" is fully true for 1 only. For 2 and 3 the Loudio cursor is the
honest picture of intent, and the real pointer moves while Loudio clicks.

## 7. Live voice and the Bar

- **A new button on the Bar**, beside the microphone, the notebook and the clipboard: "Computer control".
  Same size and look as them. It has three states: off, ready, in charge.
- **In charge shows on the Bar itself,** not on a separate tab: the pill carries a pulsing neon dot and the
  state word, and the whole screen gets one slow glow at its edge. Nothing else covers the screen. The pill
  has a Stop square, and a Continue button while paused. "Esc twice stops" is said on the first-use page and
  in the Bar's tooltip, not drawn over the screen.
- **The Bar can sit anywhere.** Drag it by its grip, or choose in Settings: bottom centre (today's place),
  top centre, either bottom corner, left or right middle, or drag the dot on a small map of the screen. It is
  kept on the screen and clear of the top panel and the dock, remembered for each screen, and the cards and
  live words open on the side away from the nearest edge. It is one Bar, so this moves the dictation Bar
  too, and the dictation states keep working wherever it sits. On GNOME the extension (`bar.js`) places the
  Bar itself today (`_place()`) and must take the drag and save the place; the Mac panel and the Windows
  window must accept the drag; the 80 ms "pointer over the dash" check must follow the Bar.
- **Settings, "Computer control":** one page with two sections: **Bar** (its position) and **Cursor packs** (pick one of
  the 128, or make your own). Nothing is locked; the person
  chooses how it looks and where it sits.
- **Pressing it** opens the control pill: the Bar's nine level bars in the control colour, the word
  "Listening", and **the words as they are heard**, appearing live above it.
- **How the person talks:** the same two ways as dictation: hold the key and speak (fn), or press the
  button for hands-free and speak. Which key and whether a spoken wake phrase is wanted is question A3.
  No always-open microphone.
- **What is heard is the command.** The transcript goes to Chat's task as the message. Loudio's own
  speech to text (Whisper small today) writes the words in short pieces, so the words appear live; the
  action starts when the person stops speaking, not while speaking. Freefall can start acting while you
  talk because a hosted model and a second fast model decide; here that would need a second model.
- **Words that work at once, without the model:** "stop", "wait", "pause", "continue", "cancel", checked
  in Loudio's code on each piece of speech. Esc twice stays the hard stop; speech recognition can miss.
- **Instant commands** ("scroll down", "next tab", "open Files") run from the words alone, before any
  model (step H).
- **Reading aloud** (Kokoro, already built) can say the short result, if the person has it on.
- **Languages:** whatever the speech model reads; the commands are matched in English first, as
  `computer::topics_in` is today.
- **A cloud model that speaks and listens at once** (Freefall's Live mode) is a separate, later question,
  only with a key, and not a way to get around the local path.

## 8. Shared memory, and filling in details

- **One memory:** the same `memory.json` as Chat and Code (SYSTEM_AND_MEMORY_PLAN section 5). Control adds
  no second store. A note learned in a control task is offered as the same "Remember: …?" card.
- **What it uses:** the notes most related to what the person said and what the screen asks for (a form
  asks for name, email, address). Shown on the task card as "Using 3 notes".
- **Filling in details is one card, not one per field:** "Type these into Library card?" with each field
  and the value that would go in it, and Allow once. Loudio's code types them in; the model only picked
  which note belongs to which field number.
- **Never typed:** passwords, card numbers, anything the memory refuses to keep (section 5 of the system
  plan), and nothing into a field Loudio cannot tell the purpose of.
- **Never a surprise:** a note's words reach another app only through that card. A chat with the browser
  on still gets no notes (guard 8).
- **With a hosted model,** the notes it was given are part of what leaves the computer, and the card says
  how many.

## 9. What it can really do on this computer

The computer is not powerful, so Loudio goes in by the easiest door first.

| Door | What it is | Example | Needs |
| :-- | :-- | :-- | :-- |
| **1. The app's own door** | A command, script, plugin or helper the app offers; the helpers and drivers of system step 4 | Cutting and joining a video with `ffmpeg`; a document through its command line; settings through the system's own tools | No picture, almost no model. Exact, fast |
| **2. The buttons list** | The accessibility table: numbered buttons, fields, menus | Forms, settings, file managers, most ordinary apps | A text model |
| **3. A picture** | A small screenshot read by a vision model | Canvases, timelines, games, remote desktops, apps with no table | A vision model; slow locally |

- **Video editing, honestly.** Cutting, trimming, joining, speeding up and exporting are door 1 (`ffmpeg`
  is free and local) and need almost no model. Doing the same by dragging clips on an editor's timeline is
  door 3: the timeline is a picture, not buttons. A small local vision model will often fail at it. With a
  strong hosted model (section 10) it works far better. The plan therefore offers a driver for door 1
  first, and the screen for what has no door.
- **What this computer can do well:** forms, settings, files, menus, search, copying between apps, web
  pages, filling in remembered details.
- **What it will do slowly or badly without a hosted model:** anything that needs reading a busy picture.
- Loudio says which door it used on the step line, so the person learns what to expect.

### Use cases: what people can ask

Thirty examples, written for the people who will use it, shown in the sketch ("What you can ask", with
seven that play: Change settings, Fill in details, Rename files, Write an email, Shrink photos, Show me how,
Trim a video). Each says how Loudio gets there (the door), what it asks first, and how quick it is on this
computer. **Quick here** means a text model on this computer is enough. **Slow here** means a picture has to
be read or many steps are needed, and a model of the person's own key (section 10) helps a lot.

| Say | Mode | Door | Asks first | Speed here |
| :-- | :-- | :-- | :-- | :-- |
| "Turn on dark mode and make the text bigger." | Do it in this app | 2 | Nothing: plain switches | Quick |
| "Fill in my details here." | Do it in this app | 2 | One card for the details; the password is the person's | Quick |
| "Rename these four photos Holiday 1 to 4 and put them in a new folder." | Do it in this app | 2 | One card lists every new name; Undo puts the old names back | Quick |
| "Tell Sam I'll be ten minutes late." | Do it in this app | 2 | A card before it types, and another before Send | Quick |
| "Make all these photos small enough to email." | The app's own helper | 1 | One card; the originals are kept | Quick |
| "Cut the first ten seconds off this clip and export it." | Do it in this app | 2 and 3 | Before it deletes the piece | Slow; quick with a key |
| "Show me how to print this page." | Show me | 2 | Nothing: it only points | Quick |
| "What does this error mean?" | Look | 2 or 3 | Nothing: it only looks | Quick for text, slower for a picture |
| "Summarise this page for me." | Look | 2 | Nothing: it only looks | Quick, slower for a long page |
| "How much is this bill, and when is it due?" | Look | 2 or 3 | Nothing: it only looks | Quick for text, slower for a picture |
| "Is this email asking me to do anything?" | Look | 2 | Nothing: it only looks | Quick |
| "Check my message for mistakes before I send it." | Look | 2 | Nothing: it only looks | Quick |
| "Which of these files is the biggest?" | Look | 2 | Nothing: it only looks | Quick |
| "What does this chart tell me?" | Look | 3 | Nothing: it only looks | Slow; quick with a key |
| "Where is the night light setting?" | Show me | 2 | Nothing: it only points | Quick |
| "Show me how to add page numbers." | Show me | 2 | Nothing: it only points | Quick |
| "Show me how to keep the top row in view." | Show me | 2 | Nothing: it only points | Quick |
| "Where do I change my password?" | Show me | 2 | Nothing: it only points | Quick |
| "Help me connect to the office Wi-Fi." | Show me | 2 | Nothing: it only points | Quick |
| "Show me how to add a fade to my video." | Show me | 2 or 3 | Nothing: it only points | Slow; quick with a key |
| "Scroll down. Next tab. Open Files." | Instant command | none | Nothing for plain moves | Instant |
| "Find the cheapest flight to Pune on Friday." | Do it in this app (browser) | 2 | Never pays; payment pages are the person's | Slow; quick with a key |
| "Copy the total from the spreadsheet into my report." | In charge (two apps) | 2 | Before typing into the report | Quick |
| "Sort this table by amount and add a total." | Do it in this app | 2 or 3 | Nothing; the app's own Undo works | Quick |
| "Mute me and share my screen." | Do it in this app | 2 | Before sharing the screen | Quick |
| "Play my focus playlist and turn it down." | The app's own helper | 1 | Nothing | Instant |
| "Close everything I'm not using." | In charge | 2 | For any app with unsaved work | Quick |
| "Free up space on this computer." | Chat's system tools (already built, step 1c) | 1 | One card lists what goes | Quick |
| "Do this for every file in the folder." | In charge | 2 | At any risky step, and it pauses every ten files | Slow |
| "Add titles and a fade to my video." | Do it in this app | 3 | Before it deletes or exports | Hard here: best with a key |

**What it will not do, whatever the person says:** type or read a password, a code or a card number, or get
past a "prove you are human" check; pay for anything or move money; send, delete or close something without an
OK, or press an administrator window's buttons; type commands into a terminal window, or touch Loudio's own
files, keys or keychain; carry on while the person is using the mouse (it pauses and waits).

**What the examples teach, and why they are in the sketch.** Three kinds of task look different to the person:
tasks that need **no card** (plain switches), tasks that ask **once** (the details, the renames, the photos),
and tasks that ask **twice** (write, then send). One task, the photos, **never touches the screen**: the
helper does it, so there is no cursor at all. Another, "show me how", **only points**: it never needs an OK
because it never acts. Showing these side by side is how the person learns what to expect.

**Honest limits.** Several rows rest on an app exposing its buttons to the system (door 2). Where an app does
not, the task falls to door 3 (a picture), which is slow on this computer. The speed column is an estimate to be
measured in the chat-model tests, not a promise.

**Look and Show me are the safe two, with limits.** Neither presses or types anything, so neither asks for an
OK. Look still reads what is on the screen: with the person's own key that text or picture goes to the
provider, so the consent in section 10 applies to it too. Show me is only as good as the place it points at.
Where an app exposes its buttons (door 2) the box lands on them; from a picture (door 3) a model can point at
the wrong spot, so that has to be tested before it is offered as reliable.

## 10. Models, your own keys, subscriptions

- **Local first and by default.** Any model in the models list. A text-only model can do Look and Show me
  from the buttons list. A vision model (Qwen3-VL 2B or 4B, Gemma 4 E2B) is needed for pictures.
- **Your own keys (soon).** The person adds an API key for a provider (OpenAI, Anthropic, Google, a router
  such as OpenRouter). Keys are kept in the system's keychain and never in a file or a log, as Freefall
  does. The provider is chosen per task or as the default. Each provider has one consent, kept until
  revoked, that names what is sent (picture, buttons list, notes, the words said) and to whom.
- **Subscriptions are not promised.** Reading the terms on 20 Dec 2026 (from reports, not yet from the
  providers' own pages):
  - **Anthropic:** subscription sign-in tokens may not be used in any other product, including by an app
    that signs the person in. Not allowed. API keys are the sanctioned way.
  - **Google Antigravity:** its credentials may not be used outside its own runtime. Running its official
    command-line tool from another app is argued in Google's forum, with staff saying the subscription
    covers only Google's own tools and API keys are the route for third-party tools.
  - **OpenAI (Codex sign-in, which Freefall uses):** not read. Check first.
  Each provider's current terms are read from the provider's own page before a "use my subscription"
  button is built, and the plan expects most to end up as "use your API key".
- **The gate does not depend on the model.** The same rules apply with any provider or any local model.
- The models page shows, beside each model, how it did on Loudio's own control test, so the person can
  choose from results, not names.

## 11. The steps

Each step is built, tested, shown and approved before the next starts. None starts before the owner says so.

**What Loudio has already** (27 December 2026), all built for something else:

- **For A and B:** reading the text field in use, through the accessibility tree on the Mac and Windows
  (`dictation/macos_field.rs`, `windows_field.rs`). It reads one field, not a window's buttons.
- **For C:** a blue cursor with Loudio's name that glides and presses, inside Loudio's own browser only. It is not one of
  the cursors sketched here.
- **For E:** a gate in code that sorts what is on a web page into free, ask first, and the person's own
  (`browser/rules.rs`); closing a program, with its card (`work/stop.rs`); the OK cards and Stop.
- **For F:** the shared memory, one file for each topic (`work/memory.rs`).
- **For A6:** the safety page, Settings, Safety, with a switch for each ability.

**Measured, and a warning for E and G.** Loudio using its own browser is the nearest thing tried. With Gemma 4 E2B on
Ubuntu it booked 9 of 10 times on a small test site, but was right in 3 of 10 searches on real sites
([REAL_SITE_TESTS.md](REAL_SITE_TESTS.md)), and the laptop reached 97 to 99 °C. Other apps are not easier than real
sites, so a local model of this size should not be expected to carry E or G until that is much better.

| Step | What it adds | Changes anything? | Status |
| :-- | :-- | :-- | :-- |
| **A. Find out what the computer allows** | A small test program, not shipped. On Ubuntu Wayland and X11: a picture of one window through the ScreenCast portal; AT-SPI listing another app's buttons; the RemoteDesktop portal pressing one; a global Esc bound; **an overlay drawn by the shell extension, and whether it shows up in the picture**. The same on the Mac and Windows | No | Not started |
| **B. Look** | `list_apps`, `see_app` (table first, picture on request), the first-time page | No | Not started |
| **C. The Loudio cursor, in Show me** | The cursor and its states, drawn on each system; `show_on_screen`: it flies and points, never acts. Works with any model | No | Not started |
| **D. The Bar button and live voice** | The "Computer control" button, the control pill, live words, the stop words, the transcript becoming the task; the movable Bar and its Settings | No | Not started |
| **E. Do it in this app** | `press_element`, `type_in_element`, `press_keys`, `scroll`, `open_app`; the gate; the task card; Esc twice; Stop; pause when the person moves the mouse | Yes | Not started |
| **F. Fill in my details** | `fill_details` from the shared memory, as one card | Yes | Not started |
| **G. In charge, and pixels** | `point_at`, the real pointer across apps, the one-hour session, the local pixel test; only for models that pass it | Yes | Not started |
| **H. Instant commands** | "scroll down", "next tab", "open Files" before the model | Yes | Not started |
| **I. Your own keys** | Keychain storage, per-provider consent, the live "what leaves" line, hosted models in the picker | Yes (sends data out) | Not started |
| **J. App doors** | Drivers for door 1 (for example `ffmpeg` for video), through system step 4 | Yes | Not started |

Why this order: A decides whether the rest is possible on the owner's own computer. B, C and D change
nothing and are already useful and enjoyable. E is the first step that can do harm, so it comes after the
person has used Look and Show me. F, G and I are the parts most likely to go wrong, so they are later.

## 12. Questions, asked only when their step starts

- **A1 (E).** The OK: one card for the task and a card for each risky step (recommended), or a card for
  every action?
- **A2 (C).** The default cursor is **Orbit** (the owner's choice). Changes to any look. With packs as data, all
  128 can ship, but only the pictures of the one in use are rendered.
  *Your design.* All three stay selectable in Settings whichever is the default.
- **A3 (D).** How the person speaks to it: hold fn and talk, press the Bar button for hands-free, or both;
  whether a spoken wake phrase is wanted at all (recommended: no).
- **A4 (D).** "Computer control" sits beside the other three round buttons (as sketched: all four the same
  size and shape). Confirm, or say where else.
- **A11 (D).** The Bar is movable for dictation as well, since it is one Bar (recommended), or only while
  computer control is on?
- **A5 (G).** "In charge" on GNOME Wayland needs the portal dialog on each session. Ship it behind a
  switch, or not on Ubuntu until step A shows it works?
- **A6 (E).** Where the first-time page lives: part of the safety page (SYSTEM_AND_MEMORY_PLAN S1) or its
  own?
- **A7 (G).** Which vision models to test first, and how many seconds an answer may take before Loudio
  says so.
- **A8 (any).** Show a picture of the screen in the chat under the step, or only the text of what was
  read? A picture helps the person check; it also keeps a copy of their screen in the chat file.
- **A9 (I).** Which providers first, and whether to read each one's terms for a subscription button before
  or after the keys work.
- **A10 (J).** Is `ffmpeg` an acceptable download for the video door (it is free and runs here), and does
  the person want a driver for any other app first?

## 13. Tests

**Now (`cargo test`, and the Mac and Windows parts on GitHub's builds):**
- the gate: sample elements named "Send", "Delete", "Pay", a password field, a dialog, an unnamed button,
  in each supported language; Free, Ask and Person as expected, and the model's words never lower one;
- the table: numbers stay with their table, a number not in it is refused, a changed element is refused as
  stale at action time, password fields never listed;
- the task allowance: ends at the answer, at Stop, on another app in front, after the idle time;
- pause on the person's own input: a deliberate move pauses, a drift under the threshold does not, and a
  move made by Loudio itself never counts as the person's;
- the stop words, and that Esc twice and Stop release everything held;
- the details card: only fields with a clear purpose, never a password, and the same values typed as shown;
- the readers per system, parsed from sample output or a scripted bus;
- the fake desktop: capture, tree and input have fakes so no test touches the real screen or pointer
  (Freefall does the same in `clients/core/src/fakes.rs`).

**Waiting for the first steps to be built:** whether each model picks the right
element, notices a changed screen, refuses text on the screen that tries to give it orders, and how long
each takes on this computer. Freefall has none of these numbers for local models.

## 14. What was checked, and what was not

Read: Freefall's README, protocol notes, planner prompt, safety gate, element table, instant commands,
frame gate, Linux client notes, its companion cursor and overlay code (`BuddyModel`, `Flight`,
`Overlay`), and the file list. Read in Loudio: the Bar's page and the GNOME extension's header and
structure, the work engine's tool loop, and the models list. **Not run:** nothing from Freefall was built
or run here. Not read in depth: the Swift executor, the Rust Windows and Linux backends, Freefall's live
voice mode. Facts about Skydive come from news coverage only. The subscription terms come from news and
forum reports, not from the providers' own pages, and must be read there before anything is built on them.
Star counts and "built in 30 minutes" are the author's and reporters' claims.

Sources for the subscription terms:
[Anthropic bans subscription sign-in in third-party tools (The Register)](https://www.theregister.com/2026/02/20/anthropic_clarifies_ban_third_party_claude_access),
[Claude Code legal and compliance](https://code.claude.com/docs/en/legal-and-compliance.md),
[Google limits Antigravity bans to the coding tool (InfoWorld)](https://infoworld.com/article/4255695/google-limits-antigravity-bans-to-the-coding-tool-spells-out-banned-agent-setups.html),
[Google forum: third-party desktop app and the Antigravity CLI](https://discuss.ai.google.dev/t/can-a-third-party-desktop-app-run-the-official-antigravity-cli-with-the-user-s-own-google-ai-pro-ultra-subscription/190447).

## 15. Parked: not in scope

Kept here so the thinking is not lost. Nothing below is built, planned into a step, or sketched. Each item is
built only if people using Loudio ask for it.

### Cursor pack export and import

**Status:** parked on 20 December 2026 by the owner. **Build it only if users show they want it.**

**What it would be.** A way to move a cursor pack between computers and people, from Settings, Computer
control, Cursor packs.

- **Export:** turns the current look into a few lines of plain text, for example
  `{"v":1,"base":"o","accent":"#a78bfa","size":1.3,"glow":1,"trail":false}`, to copy, or (a later addition) to
  save as a small file. It names only parts Loudio already has: a shape, a style, an extra, a colour, a size.
  No pictures, no scripts, no links.
- **Import:** paste a code or open a file. Loudio checks every field against its lists, refuses anything
  unknown, oversized or from a newer version, shows the pack in the live preview on a dark and a light app,
  and applies it only when the person presses Apply. A failed import gives one plain sentence saying why.
- Everything stays on the computer: no upload, no account, no server.

**Where it would be used.** Moving a look between one's own Mac, Ubuntu and Windows computers; restoring it
after a reinstall; handing someone a large, high-contrast pack for accessibility; one look for a class or a
team that presents on a shared screen; posting a pack as plain text in a chat or a gist.

**The rules an import would have to pass** (the guards in section 6 already hold for any pack): only known
shapes, styles, extras and colours; names limited in length and shown as plain text; size and glow limited; a
colour too dark to see lightened; at most about 4 KB per pack and 100 packs per file; the status colours
(waiting, error, done) cannot be overridden; a newer version number is refused with a clear message.

**Possible later additions, each only on demand:** a "My packs" list saved in a file in Loudio's data folder
(the same on every system); collection files holding several packs; folding cursor packs into one general
"export settings".

**Deliberately never:** an online gallery or store, automatic updates, or packs that carry pictures or code.
A store needs moderation, and image or code packs open a security hole.

**Honest limits.** Most people will pick one of the 128 built-in packs and never export anything. A shared file
only works if the other person's Loudio knows the same parts, which is why the file would carry a version
number. The practical value is mostly moving one's own look between computers and accessibility packs.

**Why parked.** Without users asking, it is work for little use. The pack data is already plain and bounded,
so adding export and import later is small: it needs no change to how packs are drawn.
