#!/bin/sh
# Wraps the (universal) binary into "Fast Download Manager.app" and a drag-to-install .dmg.
#   packaging/macos/make-dmg.sh <binary> <out-dir>
set -eu
BIN="$1"; OUT="$2"
VERSION=$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)
APP="$OUT/stage/Fast Download Manager.app"
rm -rf "$OUT/stage"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/fast-download-manager"
chmod +x "$APP/Contents/MacOS/fast-download-manager"
# .icns with a 512px PNG entry
python3 - "$APP/Contents/Resources/AppIcon.icns" <<'PY'
import struct, sys
png = open("assets/icons/icon-512.png", "rb").read()
open(sys.argv[1], "wb").write(b"icns" + struct.pack(">I", len(png) + 16) + b"ic09" + struct.pack(">I", len(png) + 8) + png)
PY
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Fast Download Manager</string>
<key>CFBundleDisplayName</key><string>Fast Download Manager</string>
<key>CFBundleIdentifier</key><string>app.fastdownloadmanager</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleExecutable</key><string>fast-download-manager</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
</dict></plist>
PLIST
codesign --force --deep --sign - "$APP" || true   # ad-hoc signature (no Developer ID)
ln -s /Applications "$OUT/stage/Applications"
hdiutil create -volname "Fast Download Manager" -srcfolder "$OUT/stage" -ov -format UDZO "$OUT/Fast-Download-Manager.dmg"
rm -rf "$OUT/stage"
