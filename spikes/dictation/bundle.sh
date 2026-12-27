#!/bin/sh
# macOS only: wraps the experiment in a signed .app so permissions attach to it
# rather than to the terminal. SIGN_IDENTITY="<certificate name>" to use a real
# certificate; the default is ad-hoc.
set -eu
cd "$(dirname "$0")"

cargo build --release

APP=target/LoudioSpike.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/loudio-dictation-spike "$APP/Contents/MacOS/"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key><string>io.github.sudsarkar13.loudio.spike</string>
	<key>CFBundleName</key><string>LoudioSpike</string>
	<key>CFBundleExecutable</key><string>loudio-dictation-spike</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleVersion</key><string>$(date +%s)</string>
	<key>LSUIElement</key><true/>
	<key>NSMicrophoneUsageDescription</key><string>Dictation experiment: records only while Fn is held.</string>
</dict>
</plist>
PLIST

codesign --force --options runtime \
	--entitlements ../../src-tauri/Entitlements.plist \
	--sign "${SIGN_IDENTITY:--}" "$APP"

codesign -d -r- "$APP" 2>&1 | grep designated || true
echo "Built $PWD/$APP"
