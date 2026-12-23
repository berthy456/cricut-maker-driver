#!/bin/sh
# Builds MakerAthena.app (Athena protocol over RFCOMM, AES session) on the MacBook.
set -e
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
SRC="$HERE/maker-athena.swift"
APP="$HERE/../build/MakerAthena.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>MakerAthena</string>
  <key>CFBundleIdentifier</key><string>fr.cricutdeploy.makerathena</string>
  <key>CFBundleName</key><string>MakerAthena</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSBluetoothAlwaysUsageDescription</key><string>Open a serial link to the cutting machine.</string>
  <key>NSBluetoothPeripheralUsageDescription</key><string>Open a serial link to the cutting machine.</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

swiftc -O -o "$APP/Contents/MacOS/MakerAthena" "$SRC" -framework IOBluetooth -framework Foundation 2>&1 | tee /tmp/makerathena-build.txt
chmod +x "$APP/Contents/MacOS/MakerAthena"
codesign --force --sign - "$APP"
xattr -cr "$APP"
echo "built $APP"
