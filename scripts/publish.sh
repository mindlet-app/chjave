#!/bin/sh
# Publishes the version release.sh built: a GitHub release with the disk image
# and the appcast, the file installed copies of Chjave read once a day.
#
#   1. checks      the disk image is there and notarized, its version has a
#                  section in CHANGELOG.md, its tag is free, the code is pushed,
#                  the key in the app is the one in this Mac's keychain
#   2. notes       the CHANGELOG section of the version → dist/notes-<version>.md
#   3. signatures  Sparkle's sign_update signs the disk image, then the appcast,
#                  with the private EdDSA key kept in the keychain
#   4. appcast     scripts/appcast.py → dist/appcast.xml
#   5. release     after a yes: gh release create v<version>, on the commit pushed
#
# The feed address in the app is .../releases/latest/download/appcast.xml: once
# this release is the latest, every copy finds it within a day.
#
# The private key is made once, on the Mac that publishes:
#   app/build-release/SourcePackages/artifacts/sparkle/Sparkle/bin/generate_keys
# It prints the public key, which goes in app/project.yml (CHJAVE_UPDATE_KEY).
# Keep a copy of the private key in a safe place (generate_keys -x <file>):
# without it, no installed copy can be updated again.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/app/build-release/Build/Products/Release/Chjave.app"
BIN="$ROOT/app/build-release/SourcePackages/artifacts/sparkle/Sparkle/bin"
DIST="$ROOT/dist"
REPO="mindlet-app/chjave"

fail() {
    echo "$1" >&2
    exit 2
}

[ -d "$APP" ] || fail "No release build: run scripts/release.sh first."
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
NUMBER="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP/Contents/Info.plist")"
DMG="$DIST/Chjave-$VERSION.dmg"
TAG="v$VERSION"

echo "Chjave $VERSION ($NUMBER)"
[ -f "$DMG" ] || fail "Missing $DMG: run scripts/release.sh."
xcrun stapler validate -q "$DMG" || fail "$DMG is not notarized: run scripts/release.sh with CHJAVE_NOTARY_PROFILE."
grep -q "^## \[$VERSION\]" "$ROOT/CHANGELOG.md" || fail "CHANGELOG.md has no section \"## [$VERSION]\"."
git -C "$ROOT" rev-parse -q --verify "refs/tags/$TAG" >/dev/null && fail "The tag $TAG exists already."
[ -z "$(git -C "$ROOT" status --porcelain)" ] || fail "Uncommitted changes: commit them first."
git -C "$ROOT" fetch -q origin main
[ "$(git -C "$ROOT" rev-parse HEAD)" = "$(git -C "$ROOT" rev-parse origin/main)" ] || fail "HEAD is not origin/main: push first."

# The key the app trusts must be the one that signs, or the update is refused.
IN_APP="$(/usr/libexec/PlistBuddy -c 'Print :SUPublicEDKey' "$APP/Contents/Info.plist" 2>/dev/null || true)"
IN_KEYCHAIN="$("$BIN/generate_keys" -p 2>/dev/null || true)"
[ -n "$IN_KEYCHAIN" ] || fail "No EdDSA key in the keychain: see the header of this script."
[ "$IN_APP" = "$IN_KEYCHAIN" ] || fail "The app trusts another key than the keychain's."

# CHANGELOG.md is wrapped at 90 columns. GitHub keeps every line break of a
# release page, Sparkle too: each paragraph and each item goes back on one line.
unwrap() {
    python3 -c '
import sys
out = []
for line in sys.stdin.read().splitlines():
    starts = line.startswith(("- ", "#", "|", "```")) or line[:2].rstrip(".").isdigit()
    if out and out[-1] and line.strip() and not starts and not out[-1].startswith("#"):
        out[-1] += " " + line.strip()
    else:
        out.append(line)
print("\n".join(out))
'
}

echo "Notes"
NOTES="$DIST/notes-$VERSION.md"
awk -v version="$VERSION" '
    $0 ~ "^## \\[" version "\\]" { inside = 1; next }
    inside && /^## \[/ { exit }
    inside { print }
' "$ROOT/CHANGELOG.md" | sed '/./,$!d' | unwrap >"$NOTES"
echo "  $NOTES"

echo "Signatures"
SIGNATURE="$("$BIN/sign_update" -p "$DMG")"
"$ROOT/scripts/appcast.py" --dmg "$DMG" --app "$APP" \
    --url "https://github.com/$REPO/releases/download/$TAG/Chjave-$VERSION.dmg" \
    --signature "$SIGNATURE" --notes "$NOTES" --out "$DIST/appcast.xml"
"$BIN/sign_update" "$DIST/appcast.xml"
echo "  disk image and appcast signed"

# What the release page says: the notes, then how to install.
PAGE="$DIST/release-$VERSION.md"
{
    cat "$NOTES"
    printf '\n## Install\n\n'
    printf '1. Download `Chjave-%s.dmg` below and open it.\n' "$VERSION"
    printf '2. Drag Chjave into Applications.\n\n'
    printf 'Signed with the Developer ID of Mindlet and notarized by Apple. '
    printf 'Chjave 0.2.0 and later update themselves: Settings › About.\n\n'
    printf '**Requirements:** a Mac with Apple silicon, macOS 15 or later, and GnuPG and Git (`brew install gnupg git`).\n'
} >"$PAGE"

echo
echo "Ready to publish $TAG on github.com/$REPO:"
echo "  $DMG ($(du -h "$DMG" | cut -f1 | tr -d ' '))"
echo "  $DIST/appcast.xml"
echo "  page: $PAGE"
printf "Publish? Every installed copy will be offered this version. [y/N] "
read -r answer
[ "$answer" = "y" ] || fail "Not published."

gh release create "$TAG" --repo "$REPO" --target "$(git -C "$ROOT" rev-parse HEAD)" \
    --title "Chjave $VERSION" --notes-file "$PAGE" "$DMG" "$DIST/appcast.xml"
git -C "$ROOT" fetch -q --tags origin
echo "Published: https://github.com/$REPO/releases/tag/$TAG"
