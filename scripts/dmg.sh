#!/bin/sh
# Packs target/Clean Your Mac.app into a drag-to-Applications disk image.
#   scripts/dmg.sh            -> target/Clean-Your-Mac-<version>.dmg (version from Cargo.toml)
set -e
cd "$(dirname "$0")/.."

APP="target/Clean Your Mac.app"
VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
DMG="target/Clean-Your-Mac-$VERSION.dmg"
[ -d "$APP" ] || { echo "Run ./bundle.sh first." >&2; exit 1; }

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -quiet -volname "Clean Your Mac" -srcfolder "$STAGE" -fs HFS+ -format UDZO "$DMG"
echo "$DMG"
