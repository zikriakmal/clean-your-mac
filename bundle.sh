#!/bin/sh
# Builds target/Clean Your Mac.app
set -e
# The app version comes from Cargo.toml unless VERSION is set.
VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
# One universal binary that runs natively on Apple Silicon and Intel Macs.
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
APP="target/Clean Your Mac.app/Contents"
mkdir -p "$APP/MacOS" "$APP/Resources"
lipo -create -output "$APP/MacOS/mac-cleaner" \
    target/aarch64-apple-darwin/release/mac-cleaner \
    target/x86_64-apple-darwin/release/mac-cleaner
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
# Seal the whole bundle: macOS can't match a Full Disk Access grant to an app whose signature
# doesn't verify. Ad-hoc, so access must be granted again after each new build.
codesign --force --sign - "target/Clean Your Mac.app"
codesign --verify --strict "target/Clean Your Mac.app"
echo "Built target/Clean Your Mac.app"
