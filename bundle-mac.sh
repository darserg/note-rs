#!/bin/bash
# Builds Note.app from the Rust project. Run on macOS.
set -e
cd "$(dirname "$0")"
cargo build --release

APP=Note.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "${CARGO_TARGET_DIR:-target}/release/note" "$APP/Contents/MacOS/note"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Note</string>
  <key>CFBundleIdentifier</key><string>local.note.rust</string>
  <key>CFBundleExecutable</key><string>note</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$APP"
echo "Built $PWD/$APP"
