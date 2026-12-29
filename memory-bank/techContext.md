# Tech Context — Loudio

## Stack

- Next.js 16, React 19, TypeScript 5.9, Yarn 4. Plain CSS (`app/globals.css`, `app/work.css`); icons from `lucide-react`.
- Tauri v2 with Rust.
- whisper.cpp (speech), llama.cpp (rewriting, summaries, Chat), sherpa-onnx (speaker labels, read-aloud with Kokoro), ffmpeg.
- Optional: OpenAI Whisper and NLLB-200 translation in a local Python.

Next.js here differs from older versions: read `node_modules/next/dist/docs/` before writing Next code (see `AGENTS.md`).

## Commands

```bash
yarn install
yarn tauri:dev                 # desktop app in development
yarn tauri:build               # packages for this system
yarn tauri:build:deb           # .deb only
yarn typecheck                 # `yarn lint` runs the same tsc check
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo check --release --manifest-path src-tauri/Cargo.toml
yarn version:check             # all manifests declare one version
yarn version:set <version>
```

Package with the bundled tools:

```bash
bash scripts/build-tools.sh
yarn tauri build --config src-tauri/tauri.tools.conf.json
```

## CI and releases

- `.github/workflows/ci.yml`: typecheck and build, packaging metadata (Ubuntu 22.04), Windows installer and tests, macOS tests, Ubuntu tools, snap. The Windows and macOS jobs are skipped if only documents changed since the last commit that passed.
- `.github/workflows/release.yml`: runs on a `v*` tag. The tag needs a matching `CHANGELOG.md` section.
- Channels: alpha, beta, rc, stable. The procedure is in `.claude/skills/release-manager/SKILL.md`.

## Testing notes

- Results for Chat's system jobs and memory go in `docs/SYSTEM_AND_MEMORY_TESTS.md`, per computer, when tested.
- Test one model at a time, through Loudio's own path, with the laptop charging.
- The Ubuntu laptop runs the released `.deb`; reopen it after testing.
- `scripts/model-tests/` holds the rewriting and skills tests.

## Constraints

- Dictation on Linux uses desktop portals and is tested on GNOME 50; it needs `pw-record` or `parec`.
- macOS builds are signed with Loudio's own certificate, not notarized.
- The Windows installer has no Microsoft signature.
- Android links the speech engine in; it cannot start helper programs.
