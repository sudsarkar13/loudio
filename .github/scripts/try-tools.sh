#!/usr/bin/env bash
# Converts and transcribes a spoken sentence with the tools of
# scripts/build-tools.sh, with nothing else on the PATH. The sentence comes with
# whisper.cpp's source; the smallest speech model is downloaded for it.
set -euo pipefail

tools=src-tauri/tools
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL --retry 5 -o "$work/jfk.wav" \
  https://raw.githubusercontent.com/ggml-org/whisper.cpp/5eaee0cc9024eb9e9a99469199920c8b7f5cb9ec/samples/jfk.wav
curl -fsSL --retry 5 -o "$work/tiny.bin" \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin

only_own() { env -i PATH=/usr/bin:/bin HOME="$work" "$@"; }
# As a phone records it, and back.
only_own "$tools/ffmpeg" -y -nostdin -loglevel error -i "$work/jfk.wav" -c:a aac -f mp4 "$work/jfk.m4a"
only_own "$tools/ffmpeg" -y -nostdin -loglevel error -i "$work/jfk.m4a" -ar 16000 -ac 1 -c:a pcm_s16le "$work/back.wav"
heard=$(only_own "$tools/whisper-cli" -m "$work/tiny.bin" -f "$work/back.wav" -nt 2>"$work/log") || { cat "$work/log"; exit 1; }
echo "Heard: $heard"
echo "$heard" | grep -qi "what you can do for your country"
