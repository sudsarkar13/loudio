#!/usr/bin/env bash
# Puts whisper.cpp and FFmpeg into src-tauri/tools, for a release to carry them.
# With them inside, a new Mac needs no Homebrew: only a speech model is left to
# download. Windows gets its own in windows_tools.rs. The part for Linux is
# written but never ran: see section 23 of docs/FEATURE_GUIDE.md.
#
#   bash scripts/build-tools.sh
#   yarn tauri build --config src-tauri/tauri.tools.conf.json
#
# Every download is of a fixed version and checked against its digest.
# LOUDIO_TOOLS_CACHE is a folder that keeps the downloads and the builds.
set -euo pipefail

FFMPEG=9.1
FFMPEG_SHA=1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433
# whisper.cpp 1.9.6, the same one as on Windows.
WHISPER_BUILD=b5907
WHISPER_COMMIT=5eaee0cc9024eb9e9a99469199920c8b7f5cb9ec
WHISPER_SOURCE_SHA=2779bca626cadd18674fdd41ffa73e4fbf2dd90df5977d96fd36c97c1c9b68c9
WHISPER_UBUNTU_SHA=a6199027fe5b4239c84171d2bca4c0ff44ec86a515494d5a39b237b212d429bd
# The oldest macOS that Loudio runs on, as in tauri.conf.json.
export MACOSX_DEPLOYMENT_TARGET=13.0

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
tools="$root/src-tauri/tools"
cache="${LOUDIO_TOOLS_CACHE:-$root/.tools-cache}"
system="$(uname -s)-$(uname -m)"
jobs=$(getconf _NPROCESSORS_ONLN)
mkdir -p "$cache"

case "$system" in
	Darwin-arm64 | Darwin-x86_64 | Linux-x86_64) ;;
	*) echo "There are no tools for $system." >&2; exit 1 ;;
esac

sha256() {
	if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

# fetch <address> <file> <digest>
fetch() {
	if [ ! -f "$2" ] || [ "$(sha256 "$2")" != "$3" ]; then
		curl -fL --retry 5 --retry-all-errors -o "$2" "$1"
	fi
	if [ "$(sha256 "$2")" != "$3" ]; then
		rm -f "$2"
		echo "$1 is not the file it should be." >&2
		exit 1
	fi
}

# unpack <archive> <folder>, without the folder the archive holds it all in
unpack() {
	rm -rf "$2"
	mkdir -p "$2"
	tar -xf "$1" -C "$2" --strip-components 1
}

# FFmpeg from its authors' source, with nothing but its own code in it: that
# keeps it under the LGPL, and free of libraries a computer may not have. It
# reads every sound FFmpeg knows; it writes only what Loudio asks for.
ffmpeg() {
	local source="$cache/ffmpeg-$FFMPEG"
	if [ ! -x "$source/ffmpeg" ]; then
		fetch "https://ffmpeg.org/releases/ffmpeg-$FFMPEG.tar.xz" "$source.tar.xz" "$FFMPEG_SHA"
		unpack "$source.tar.xz" "$source"
		local extra=()
		# Only makes video faster, which Loudio does not look at.
		[ "$(uname -m)" = x86_64 ] && extra+=(--disable-x86asm)
		(
			cd "$source"
			./configure --disable-autodetect --disable-doc --disable-debug --disable-network \
				--disable-ffplay --disable-ffprobe --disable-devices --enable-indev=lavfi \
				--disable-encoders --enable-encoder=aac,pcm_s16le,pcm_f32le,wrapped_avframe \
				--disable-muxers --enable-muxer=wav,mp4,ipod,null,pcm_s16le,pcm_f32le \
				--disable-hwaccels ${extra[@]+"${extra[@]}"}
			make -j"$jobs" ffmpeg
		)
	fi
	install -m 755 "$source/ffmpeg" "$tools/ffmpeg"
	cp "$source/COPYING.LGPLv2.1" "$tools/licenses/ffmpeg.txt"
}

# There is no whisper-cli for macOS to download, so it is built here: one file,
# with the code for the graphics card in it.
whisper_macos() {
	local source="$cache/whisper-$WHISPER_BUILD"
	if [ ! -x "$source/build/bin/whisper-cli" ]; then
		fetch "https://github.com/ggml-org/whisper.cpp/archive/$WHISPER_COMMIT.tar.gz" "$source.tar.gz" "$WHISPER_SOURCE_SHA"
		unpack "$source.tar.gz" "$source"
		cmake -S "$source" -B "$source/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
			-DGGML_NATIVE=OFF -DGGML_OPENMP=OFF -DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON \
			-DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_SERVER=OFF
		cmake --build "$source/build" --target whisper-cli -j "$jobs"
	fi
	install -m 755 "$source/build/bin/whisper-cli" "$tools/whisper-cli"
	strip -x "$tools/whisper-cli"
	cp "$source/LICENSE" "$tools/licenses/whisper.cpp.txt"
}

# The build whisper.cpp's authors publish. It picks the code for this processor
# when it starts. Every file is copied under the one name it is looked for by.
whisper_linux() {
	local source="$cache/whisper-$WHISPER_BUILD-ubuntu"
	fetch "https://github.com/ggml-org/whisper.cpp/releases/download/$WHISPER_BUILD/whisper-bin-ubuntu-x64.tar.gz" \
		"$source.tar.gz" "$WHISPER_UBUNTU_SHA"
	unpack "$source.tar.gz" "$source"
	install -m 755 "$source/whisper-cli" "$tools/whisper-cli"
	local file
	for file in "$source"/libwhisper.so.1 "$source"/libggml.so.1 "$source"/libggml-base.so.1 "$source"/libggml-cpu-*.so; do
		install -m 644 "$(readlink -f "$file")" "$tools/$(basename "$file")"
	done
	# Part of GCC, and not on every computer. Its licence allows this.
	file=$(ldconfig -p | awk '/libgomp\.so\.1 .*x86-64/ { print $NF; exit }')
	install -m 644 "$(readlink -f "$file")" "$tools/libgomp.so.1"
	cp "$source/LICENSE" "$tools/licenses/whisper.cpp.txt"
}

# Nothing may come from where only a developer has it.
check() {
	local program strangers
	for program in whisper-cli ffmpeg; do
		if [ "$(uname -s)" = Darwin ]; then
			strangers=$(otool -L "$tools/$program" | tail -n +2 | grep -vE '^\s*(/usr/lib/|/System/)' || true)
		else
			strangers=$(env -u LD_LIBRARY_PATH ldd "$tools/$program" | grep -E 'not found|/usr/local|/home' | grep -v "$tools" || true)
		fi
		if [ -n "$strangers" ]; then
			echo "$program needs what a new computer does not have:" >&2
			echo "$strangers" >&2
			exit 1
		fi
	done
	"$tools/whisper-cli" -h >/dev/null 2>&1
	"$tools/ffmpeg" -version | head -1
}

rm -rf "$tools"
mkdir -p "$tools/licenses"
ffmpeg
if [ "$(uname -s)" = Darwin ]; then whisper_macos; else whisper_linux; fi
cat > "$tools/licenses/README.txt" <<TEXT
Loudio starts these programs; they are not part of its own code.

FFmpeg $FFMPEG, LGPL 2.1 or later: https://ffmpeg.org/releases/ffmpeg-$FFMPEG.tar.xz
whisper.cpp 1.9.6, MIT: https://github.com/ggml-org/whisper.cpp/tree/$WHISPER_COMMIT
On Linux also libgomp, part of GCC, GPL 3 with the GCC Runtime Library Exception.

How they are built: https://github.com/sudsarkar13/loudio/blob/main/scripts/build-tools.sh
TEXT
check
du -sh "$tools"
