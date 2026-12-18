#!/bin/sh
# Cuts a release: bumps the version, runs the CI checks, commits, tags vX.Y.Z and (after asking)
# pushes. The pushed tag makes GitHub Actions build the app and publish the GitHub Release.
#
#   scripts/release.sh 0.2.0
set -e
cd "$(dirname "$0")/.."

VERSION="$1"
TAG="v$VERSION"
if ! echo "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "usage: scripts/release.sh X.Y.Z   (current: $(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))" >&2
    exit 1
fi
if [ "$(git branch --show-current)" != main ]; then
    echo "Release from main (you're on $(git branch --show-current))." >&2
    exit 1
fi
if [ -n "$(git status --porcelain)" ]; then
    echo "Commit or stash your changes first:" >&2
    git status --short >&2
    exit 1
fi
if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
    echo "Tag $TAG already exists." >&2
    exit 1
fi

# Bump the package version (first `version =` line is [package]) and refresh Cargo.lock.
sed -i '' "1,/^version = /s/^version = \".*\"/version = \"$VERSION\"/" Cargo.toml
cargo check -q

echo "Running the CI checks…"
cargo fmt --check
cargo clippy -q --all-targets -- -D warnings
cargo test -q

# Releasing the version Cargo.toml already has (e.g. the first release) needs no commit.
UNDO="git tag -d $TAG"
if ! git diff --quiet; then
    git commit -q -am "chore: release $TAG"
    UNDO="$UNDO && git reset --hard HEAD~1"
fi
git tag -a "$TAG" -m "Clean Your Mac $TAG"
echo "Tagged $TAG."

printf "Push main and %s to origin now? This publishes the release. [y/N] " "$TAG"
read -r answer
if [ "$answer" = y ] || [ "$answer" = Y ]; then
    git push origin main "$TAG"
    echo "Pushed. GitHub Actions is building the release:"
    echo "  https://github.com/zikriakmal/clean-your-mac/actions"
else
    echo "Not pushed. When ready:  git push origin main $TAG"
    echo "To undo:                 $UNDO"
fi
