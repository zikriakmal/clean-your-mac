#!/bin/sh
# Builds target/Clean Your Mac.app
set -e
# The app version comes from Cargo.toml unless VERSION is set.
VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
cargo build --release
APP="target/Clean Your Mac.app/Contents"
mkdir -p "$APP/MacOS" "$APP/Resources"
cp target/release/mac-cleaner "$APP/MacOS/"
cp assets/AppIcon.icns "$APP/Resources/"
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Clean Your Mac</string>
<key>CFBundleShortVersionString</key><string>${VERSION:-0.1.0}</string>
<key>CFBundleIdentifier</key><string>local.clean-your-mac</string>
<key>CFBundleExecutable</key><string>mac-cleaner</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
echo "Built target/Clean Your Mac.app"
