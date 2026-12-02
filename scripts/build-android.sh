#!/usr/bin/env bash
# Builds the Android APK (64-bit ARM). Needs the Android SDK and NDK, a JDK and
# CMake. Nothing is signed for release or uploaded.
#
#   scripts/build-android.sh            debug APK, for testing
set -euo pipefail
cd "$(dirname "$0")/.."

: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK folder}"
# The newest installed NDK, unless one is already chosen.
NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/$(ls "$ANDROID_HOME/ndk" | sort -V | tail -1)}"
[ -d "$NDK_HOME/toolchains" ] || { echo "No Android NDK found. Install one in Android Studio's SDK Manager." >&2; exit 1; }
export NDK_HOME

llvm=$(echo "$NDK_HOME"/toolchains/llvm/prebuilt/*)

# whisper.cpp is compiled with CMake and bound with bindgen.
export CMAKE_TOOLCHAIN_FILE="$PWD/scripts/android/arm64.toolchain.cmake"
export BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$llvm/sysroot --target=aarch64-linux-android24"
# Do not tune for the build machine, and need no OpenMP runtime on the phone.
export GGML_NATIVE=OFF GGML_OPENMP=OFF
# Dot-product and half-precision instructions: most of the speed of the engine on
# a phone. Every phone from about 2018 has them; the engine checks at runtime and
# refuses politely on one that does not.
export GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16
# Debug symbols make the APK and the build folder several times larger.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_INCREMENTAL=false

# The gen/ folder is not kept, so it is recreated and adjusted on every machine.
[ -d src-tauri/gen/android ] || yarn tauri android init --ci

manifest=src-tauri/gen/android/app/src/main/AndroidManifest.xml
for permission in RECORD_AUDIO MODIFY_AUDIO_SETTINGS; do
	if ! grep -q "android.permission.$permission" "$manifest"; then
		sed -i.bak "s|<uses-permission android:name=\"android.permission.INTERNET\" />|&\\
    <uses-permission android:name=\"android.permission.$permission\" />|" "$manifest" && rm "$manifest.bak"
		grep -q "android.permission.$permission" "$manifest" || { echo "Could not add $permission." >&2; exit 1; }
	fi
done

# The app's own Android code: the activity and the floating dictation service.
main=src-tauri/gen/android/app/src/main
cp src-tauri/android/*.kt "$main/java/io/github/sudsarkar13/loudio/"
mkdir -p "$main/res/xml" "$main/res/values"
cp src-tauri/android/res/xml/*.xml "$main/res/xml/"
cp src-tauri/android/res/values/*.xml "$main/res/values/"

if ! grep -q 'android:name=".DictationService"' "$manifest"; then
	sed -i.bak 's|</application>|    <service\
            android:name=".DictationService"\
            android:label="@string/dictation_service_label"\
            android:permission="android.permission.BIND_ACCESSIBILITY_SERVICE"\
            android:exported="true">\
            <intent-filter>\
                <action android:name="android.accessibilityservice.AccessibilityService" />\
            </intent-filter>\
            <meta-data\
                android:name="android.accessibilityservice"\
                android:resource="@xml/dictation_service" />\
        </service>\
    </application>|' "$manifest" && rm "$manifest.bak"
	grep -q 'android:name=".DictationService"' "$manifest" || { echo "Could not add the dictation service." >&2; exit 1; }
fi

# Rust finds this method by name, so release builds must not rename it.
echo '-keep class io.github.sudsarkar13.loudio.DictationEngine { *; }' \
	>src-tauri/gen/android/app/proguard-loudio.pro

# whisper-rs-sys 0.15 decides what to link by looking at the machine it builds
# on, so a Mac asks for ggml-blas even for Android, where it is never built. An
# empty library satisfies the linker; nothing refers to anything in it.
if [ "$(uname -s)" = Darwin ]; then
	stubs="$PWD/src-tauri/target/android-stubs"
	mkdir -p "$stubs"
	"$llvm/bin/llvm-ar" crs "$stubs/libggml-blas.a"
	export RUSTFLAGS="${RUSTFLAGS:-} -L native=$stubs"
fi

yarn tauri android build --debug --apk --target aarch64
