#!/bin/sh
# Prints the release description for a tag: .github/release-notes.md plus the commits since the
# previous tag.   scripts/release-notes.sh v0.2.0
set -e
cd "$(dirname "$0")/.."

TAG="$1"
[ -n "$TAG" ] || { echo "usage: scripts/release-notes.sh vX.Y.Z" >&2; exit 1; }
PREVIOUS="$(git describe --tags --abbrev=0 "$TAG^" 2>/dev/null || true)"

sed "s/{{VERSION}}/${TAG#v}/g" .github/release-notes.md
echo
echo "## What's changed"
echo
git log --no-merges --pretty='- %s' ${PREVIOUS:+"$PREVIOUS.."}"$TAG" | grep -v '^- chore: release ' || echo "- First release"
if [ -n "$PREVIOUS" ]; then
    echo
    echo "**Full changelog:** https://github.com/zikriakmal/clean-your-mac/compare/$PREVIOUS...$TAG"
fi
