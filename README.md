<p align="center">
  <img src="public/loudio-logo.png" alt="Loudio logo" width="120" />
</p>

<!-- The logo in colour, and in one colour for plain backgrounds:
     public/loudio-logo-mono-light.png (white) and -mono-dark.png (black),
     drawn by scripts/logo-mono.py. -->

<h1 align="center">Loudio</h1>

<p align="center">
  <strong>Free, private dictation for your desktop.</strong><br />
  Speak in any app and your words are typed where the cursor is,
  transcribed on your own computer. No account needed, nothing uploaded without your OK.
</p>

<p align="center">
  <a href="https://github.com/sudsarkar13/loudio/releases"><img alt="Latest build, including alpha and beta" src="https://img.shields.io/github/v/release/sudsarkar13/loudio?include_prereleases&label=latest%20build&color=orange" /></a>
  <a href="https://github.com/sudsarkar13/loudio/releases/latest"><img alt="Stable release" src="https://img.shields.io/github/v/release/sudsarkar13/loudio?label=stable" /></a>
  <a href="https://github.com/sudsarkar13/loudio/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/sudsarkar13/loudio/ci.yml?branch=main&label=CI" /></a>
  <a href="https://github.com/sudsarkar13/loudio/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/sudsarkar13/loudio/total" /></a>
  <a href="LICENSE"><img alt="Licence: MIT" src="https://img.shields.io/github/license/sudsarkar13/loudio" /></a>
</p>
<p align="center">
  <img alt="macOS (Apple Silicon)" src="https://img.shields.io/badge/macOS-Apple%20Silicon-000000?logo=apple&logoColor=white" />
  <img alt="Linux" src="https://img.shields.io/badge/Linux-.deb%20%7C%20snap-FCC624?logo=linux&logoColor=black" />
  <img alt="Windows" src="https://img.shields.io/badge/Windows-alpha-0078D4?logo=windows&logoColor=white" />
  <img alt="Android: experimental" src="https://img.shields.io/badge/Android-experimental-lightgrey?logo=android&logoColor=white" />
  <img alt="Built with Tauri" src="https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white" />
  <img alt="Next.js" src="https://img.shields.io/badge/Next.js-16-000000?logo=nextdotjs&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-000000?logo=rust&logoColor=white" />
  <img alt="whisper.cpp" src="https://img.shields.io/badge/speech-whisper.cpp-6E40C9" />
</p>

<p align="center">
  <a href="https://snapcraft.io/loudio">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://snapcraft.io/en/light/install.svg" />
      <img alt="Get it from the Snap Store" src="https://snapcraft.io/en/dark/install.svg" height="56" />
    </picture>
  </a>
</p>

## Release status

Loudio 1.1 moves through four channels, one after the other:

| Channel | For | Status |
| :-- | :-- | :-- |
| **Alpha** (`v1.1.0-alpha.N`) | Developers and testers | **Now:** being tested on macOS, Linux and Windows |
| **Beta** (`v1.1.0-beta.N`) | Early users | After alpha is confirmed on all three |
| **Release candidate** (`v1.1.0-rc.N`) | Everyone, last checks | After beta |
| **Stable** (`v1.1.0`) | Everyone | Final |

Alpha, beta and release candidates are GitHub prereleases: they are never
marked latest, and installs from them get their own update feed, so a stable
install is never moved onto a test build. The current stable release is
**v1.0.7**.

## Screenshots

<p align="center">
  <img src="docs/screenshots/01-help.png" alt="What Loudio does: dictation in any app, tones, notes and snippets" width="49%" />
  <img src="docs/screenshots/04-models.png" alt="Speech and rewriting models, and how each fits this computer" width="49%" />
</p>
<p align="center">
  <img src="docs/screenshots/02-voice-commands.png" alt="Voice commands for editing selected text" width="32%" />
  <img src="docs/screenshots/03-settings.png" alt="Settings for dictation, editing by voice and notes in calls" width="32%" />
  <img src="docs/screenshots/05-model-details.png" alt="A model's details: size, memory, licence and source" width="32%" />
</p>

Desktop screenshots, taken on macOS. Android screenshots follow once the Android
app is developed ([plan](docs/ANDROID_PLAN.md)).

## What it does

- 🎙️ **Dictation in any app.** Hold `fn`, speak, let go: the text is typed at
  your cursor. Press twice for hands-free.
- 🪶 **The Bar.** A thin line at the bottom of the screen that shows what Loudio
  is doing, without ever taking the keyboard from your app.
- ✍️ **Tones.** Exact, Light, Clearer or Shorter, always punctuated, and checked
  against what you said.
- 🗣️ **Editing by voice.** Select text and say "make this shorter",
  "fix the grammar", "translate this to Hindi" or "fix spelling".
- 📖 **A Dictionary that learns.** Fix a misheard word once and Loudio learns it,
  shows you where else the same mistake is, and fixes those too.
- ✂️ **Snippets.** Say "my work email", get the address.
- 📝 **Notes for calls.** Records you and the others, labels speakers, and writes
  a summary with decisions and action items. Offered when a call starts.
- 🧠 **Choose your models.** Every Whisper and rewriting model Loudio can run,
  with how each fits your computer and a suggestion for it.
- 🔒 **Private by design.** Everything runs locally. Dictation audio is never
  kept; a meeting's recording stays on your computer until you delete it.
- 🔄 **Updates itself**, signed, with separate feeds for stable and test builds.

The complete list is in **[docs/FEATURES.md](docs/FEATURES.md)**. How each feature works, with
pictures and what is missing on each system, is in the
**[feature guide](docs/FEATURE_GUIDE.md)**.

## Platforms

| | macOS (Apple Silicon) | Linux (Ubuntu) | Windows | Android |
| :-- | :-- | :-- | :-- | :-- |
| Package | `.dmg` | `.deb`, snap | Installer (alpha) | Debug APK |
| App window, History, files | Tested | Tested | Tested on Windows 11 | Older screen |
| Dictation in any app | Tested | Tested on GNOME (Wayland) | Tested on Windows 11 | Experimental ([plan](docs/ANDROID_PLAN.md)) |
| Bar | Tested | Tested on GNOME 50 | Tested on Windows 11 | None |
| Learning from fixes, editing by voice | Tested | Tested on GNOME 50, not in terminals | Built, not tested | None |

On Linux, dictation uses the desktop's portals for the held key and for typing,
so it works on Wayland without extra permissions. It is tested on GNOME 50. It
needs `pw-record` or `parec` installed. The text is pasted with Ctrl+V, or with
Shift+Insert in a terminal, and the old clipboard is put back after it. The Bar is drawn by a small GNOME extension, installed from **Settings →
Dictation**. The extension also reads the text field in use, for Loudio alone, to
continue your sentence, learn from your fixes and edit what you select; password
fields are never read.

## Install

### Windows

Part of the alphas from v1.1.0-alpha.8 on, not of the stable release yet. Download
`Loudio_<version>_x64-setup.exe` from the
[releases](https://github.com/sudsarkar13/loudio/releases) and open it. It asks nothing
and opens Loudio. Press **Set up Loudio** there: it downloads what Loudio needs into
Loudio's own folder and turns dictation on. Hold right Ctrl to dictate.

The file is not signed with a Microsoft certificate. If Windows shows "Windows
protected your PC", choose **More info**, then **Run anyway**.

### macOS

Download `Loudio_<version>_aarch64.dmg` from the
[releases](https://github.com/sudsarkar13/loudio/releases) (the latest stable,
or an alpha to help test), open it and drag Loudio into **Applications**. Open
it from Applications, not from the disk image: a copy run from the disk image
cannot update itself, and the access you give it does not last.

Loudio is signed with its own certificate rather than notarized by Apple, so
macOS blocks the first launch once:

- **macOS 15 and later:** close the warning, open **System Settings → Privacy &
  Security**, click **Open Anyway** next to Loudio, and confirm.
- **macOS 13 and 14:** right-click Loudio, choose **Open**, then **Open** again.

Updates install without this step.

Press **Set up Loudio**: it downloads a speech model and turns dictation on. Then
click **Allow access** on Home. macOS asks once each for **Microphone** (to hear you),
**Input Monitoring** (to see the key you hold) and **Accessibility** (to type at
your cursor). Updates keep the permissions. If pressing fn also opens the emoji
picker, set **Press 🌐 key to** to **Do Nothing** in **System Settings →
Keyboard**, or choose another key in Loudio.

Releases up to and including **v1.0.4** shipped without a bundle signature, so
macOS may refuse them with **"Loudio is damaged and can't be opened"**. Clear the
quarantine flag instead:

```bash
xattr -dr com.apple.quarantine /Applications/Loudio.app
```

### Ubuntu / Debian

Download `Loudio_<version>_amd64.deb` from the
[releases](https://github.com/sudsarkar13/loudio/releases), double-click it and
press **Install**. Or in a terminal:

```bash
sudo apt install ./Loudio_<version>_amd64.deb
```

Open Loudio and press **Set up Loudio**: it downloads a speech model and turns
dictation on. Then click **Allow access** on Home. Your desktop asks for the key to
hold, then whether Loudio may type. GNOME calls that Remote Desktop: switch on
**Allow Remote Interaction** and press **Share**. `ffmpeg` and `whisper.cpp` are
inside the package; if you have your own, they are used first.

The snap carries them too:

```bash
sudo snap install loudio --beta
```

A Flathub package is in preparation.

## How it works

1. The microphone is recorded while you hold the key, on your computer.
2. With Auto Detect, the recording is cut at your pauses so each phrase keeps its
   own language.
3. **whisper.cpp** turns speech into text, with your Dictionary as a hint.
4. Learned fixes are applied; silence, invented phrases and repeats are removed.
5. The chosen tone runs (Clearer and Shorter use a small local model through
   **llama.cpp**), checked against your words.
6. Snippets are expanded and the text is typed at your cursor.

Notes use **sherpa-onnx** speaker models to label who said what.

## Tech stack

- **App:** Tauri v2 (Rust) with a Next.js 16 + React 19 + TypeScript interface
- **Speech to text:** whisper.cpp (`whisper-cli`)
- **Rewriting, summaries:** llama.cpp (`llama-server`) with a GGUF model
- **Speaker labels:** sherpa-onnx
- **Audio conversion:** ffmpeg
- **Translation (optional):** NLLB-200 in a local Python engine

## Project structure

```text
loudio/
├── app/                 # Next.js App Router: the main window and the Bar (/bar)
├── components/          # React components (home pages, the Bar, setup)
├── lib/                 # Tauri bindings, settings, shared helpers
├── public/              # Static assets, including the logo
├── src-tauri/           # Rust backend: dictation, models, notes, updates
│   └── android/         # Kotlin for the experimental Android app
├── scripts/             # Version, Android build and logo scripts
└── docs/                # Features, plans and platform notes
```

## Documentation

- [Feature guide](docs/FEATURE_GUIDE.md): how each feature works, looks and moves, its code,
  and its state on each system. Start here to build a feature on another system
- [Features](docs/FEATURES.md): the short list of everything Loudio does today
- [Android plan and progress](docs/ANDROID_PLAN.md), and [Android build notes](docs/ANDROID.md)
- [Own speech model plan](docs/LOUDIO_MODEL_PLAN.md)
- [Self-signed code signing on macOS](docs/SELF_SIGNED_CODESIGNING.md)
- [Store screenshots](docs/screenshots/README.md)

## Development

Prerequisites: Node.js 20+, Yarn 4, the stable Rust toolchain; macOS for `.app`
and `.dmg` builds, Ubuntu 22.04+ for `.deb` builds.

```bash
yarn install         # dependencies
yarn tauri:dev       # run the desktop app in development
yarn tauri:build     # build packages for this system
yarn tauri:build:deb # Ubuntu/Debian package only
```

A build of your own uses the `ffmpeg` and `whisper-cli` on your computer. To put
them inside it, as a release for macOS and Ubuntu does, build them first (this needs
`cmake`, and on Ubuntu `unzip` and `zstd`):

```bash
bash scripts/build-tools.sh
yarn tauri build --config src-tauri/tauri.tools.conf.json
```

Other scripts:

- `yarn dev`: the web interface alone, on port 3000
- `yarn typecheck`: TypeScript checks
- `yarn version:check`: assert every manifest declares the same version
- `yarn version:set <version>`: set the version across every manifest

Checks before a change:

```bash
yarn typecheck
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo check --release --manifest-path src-tauri/Cargo.toml
```

The release check matters on its own: the development-only agent bridge is
compiled out of release builds, so a change that only compiles in debug will
pass `cargo check` and still fail to ship.

## Troubleshooting

### Something is missing and Loudio will not transcribe

Open **Help → System Readiness…**. It reports what is installed, what is missing
and where each file and tool is, and can install most of it for you, or give you
the exact command to run yourself.

### Microphone audio could not be converted

Open **Help → System Readiness…** to see whether FFmpeg is found. In a build of
your own, check that `ffmpeg` is on your PATH, or set `LOUDIO_FFMPEG_PATH`.

### Loudio keeps asking for microphone access

Grant it once in Settings. If the prompt returns on every launch, check that
microphone access is still allowed for Loudio in your system's privacy settings.
A locally built app and an installed one are separate apps to the system, so
each asks once.

## Releases

Releases are **tag-driven**. Pushing an annotated `v*` tag runs
[`.github/workflows/release.yml`](.github/workflows/release.yml), which builds
every artifact and publishes the GitHub Release:

| Artifact | Platform |
| :-- | :-- |
| `Loudio_<version>_aarch64.dmg` | macOS, Apple Silicon (M1 and later) |
| `Loudio_<version>_amd64.deb` | Ubuntu / Debian |
| `SHA256SUMS` | Checksums for all of the above |

Intel Macs are not built for: Apple is ending Intel support in macOS, and an
x86_64 build warns on launch that its architecture is going away.

The channel comes from the tag: `v1.1.0` is Stable, while `v1.1.0-rc.1`,
`v1.1.0-beta.1` and `v1.1.0-alpha.1` publish as prereleases and are never marked
latest. The full procedure lives in
[`.claude/skills/release-manager/SKILL.md`](.claude/skills/release-manager/SKILL.md).

## Licence

MIT. See [LICENSE](LICENSE). Models downloaded from the Models page have their
own licences, shown in each model's details.

## Author

Created by **[Sudeepta Sarkar](https://sudeeptasarkar.in)**.

## Logo

| Colour | One colour |
| :---: | :---: |
| <img src="public/loudio-logo.png" alt="Loudio logo in colour" width="140" /> | <picture><source media="(prefers-color-scheme: dark)" srcset="public/loudio-logo-mono-light.png" /><img src="public/loudio-logo-mono-dark.png" alt="Loudio logo in one colour" width="140" /></picture> |

The one-colour logo is drawn from the colour one by `scripts/logo-mono.py`: white
for dark backgrounds, black for light ones.
