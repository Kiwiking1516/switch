#!/bin/sh
# Build a double-clickable Switch.app and put it in a folder (default: /Applications).
set -e
cd "$(dirname "$0")"
DEST="${1:-/Applications}"
# keep the builder's home folder out of the binary
RUSTFLAGS="--remap-path-prefix=$HOME=~" cargo build --release
APP="$DEST/Switch.app"
ID="io.github.kiwiking1516.switch"
# never replace some other app that happens to be called Switch
if [ -e "$APP" ] && [ "$(defaults read "$(cd "$APP" && pwd)/Contents/Info" CFBundleIdentifier 2>/dev/null)" != "$ID" ]; then
  echo "$APP is a different app. Choose another folder: sh bundle.sh <folder>" >&2
  exit 1
fi
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp icon/AppIcon.icns "$APP/Contents/Resources/"
cp target/release/switch "$APP/Contents/MacOS/Switch"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Switch</string>
<key>CFBundleExecutable</key><string>Switch</string>
<key>CFBundleIdentifier</key><string>$ID</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSMicrophoneUsageDescription</key><string>Windows games and programs you run in Switch can use the microphone, for example for voice chat.</string>
</dict></plist>
PLIST
codesign --force --sign - "$APP" 2>/dev/null || true
echo "$APP"
