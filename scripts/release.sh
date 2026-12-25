#!/bin/sh
# Builds the version of Chjave that gets installed: a release build, in a disk image.
#
#   1. scripts/build-core.sh   Rust core → Swift package, and the command
#   2. xcodegen                app/project.yml → Chjave.xcodeproj
#   3. xcodebuild              compiles the app, Release configuration, and puts the
#                              command and the browser extension in it
#   4. scripts/sign-app.sh     signs it, what is inside first (see below)
#   5. scripts/make-dmg.sh     wraps it in dist/Chjave-<version>.dmg, laid out by Finder
#   6. notarytool, stapler     asks Apple to check it (only when asked, see below)
#
# Signing. A Mac refuses to open an app from the Internet unless Apple knows who
# made it. Two environment variables decide how far this script goes:
#
#   (nothing set)            Signed "ad hoc": runs on this Mac. Another Mac will
#                            refuse it. Good for trying the real build at home.
#
#   CHJAVE_SIGN_IDENTITY     The name of a "Developer ID Application" certificate,
#                            as printed by: security find-identity -v -p codesigning
#                            Ours: "Developer ID Application: Mindlet (H852PCKRZ7)"
#                            The app is then signed for every Mac.
#
#   CHJAVE_NOTARY_PROFILE    The name of a keychain profile made once with:
#                            xcrun notarytool store-credentials <name>
#                            The disk image is then sent to Apple, and the answer
#                            is stapled to it. Needs CHJAVE_SIGN_IDENTITY.
#
# Nothing is published: the result stays in dist/. scripts/publish.sh puts it
# on GitHub, with the appcast that tells installed copies about it.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$ROOT/app"
BUILD="$APP_DIR/build-release"   # apart from app/build, which holds the debug build
DIST="$ROOT/dist"
IDENTITY="${CHJAVE_SIGN_IDENTITY:--}"
PROFILE="${CHJAVE_NOTARY_PROFILE:-}"

if [ -n "$PROFILE" ] && [ "$IDENTITY" = "-" ]; then
    echo "CHJAVE_NOTARY_PROFILE needs CHJAVE_SIGN_IDENTITY: Apple only checks apps signed with a Developer ID." >&2
    exit 2
fi

"$ROOT/scripts/build-core.sh" --mac

cd "$APP_DIR"
echo "Xcode project"
xcodegen generate --quiet

echo "Mac app (release)"
xcodebuild -project Chjave.xcodeproj -scheme Chjave -configuration Release \
    -destination "platform=macOS,arch=arm64" -derivedDataPath "$BUILD" -quiet build

APP="$BUILD/Build/Products/Release/Chjave.app"
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
NUMBER="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP/Contents/Info.plist")"

# A build for other Macs must be able to check its updates: without the public
# key, Sparkle would refuse every one, and the app would never update again.
KEY="$(/usr/libexec/PlistBuddy -c 'Print :SUPublicEDKey' "$APP/Contents/Info.plist" 2>/dev/null || true)"
if [ -z "$KEY" ] && [ "$IDENTITY" != "-" ]; then
    echo "No update key: set CHJAVE_UPDATE_KEY in app/project.yml (see Releasing in CONTRIBUTING.md)." >&2
    exit 2
fi

# The command and the extension go out with the app: one version for the three.
for CARRIED in \
    "$("$APP/Contents/Helpers/chjave" --version | cut -d' ' -f2)" \
    "$(plutil -extract version raw -o - "$APP/Contents/Resources/browser-extension/manifest.json")"; do
    if [ "$CARRIED" != "$VERSION" ]; then
        echo "The app is $VERSION, but it carries $CARRIED: see crates/chjave-cli/Cargo.toml and browser/extension/manifest.json." >&2
        exit 2
    fi
done

echo "Signature"
"$ROOT/scripts/sign-app.sh" "$APP" "$IDENTITY"
if [ "$IDENTITY" = "-" ]; then
    echo "  ad hoc: this build runs on this Mac only"
else
    echo "  $IDENTITY"
fi

echo "Disk image"
DMG="$DIST/Chjave-$VERSION.dmg"
mkdir -p "$DIST"
# The app, Applications, and the background that says to drag one onto the other.
"$ROOT/scripts/make-dmg.sh" "$APP" "$DMG" "Chjave $VERSION"

if [ "$IDENTITY" != "-" ]; then
    codesign --force --sign "$IDENTITY" --timestamp "$DMG"
fi

if [ -n "$PROFILE" ]; then
    echo "Notarization (a few minutes)"
    xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
    xcrun stapler staple "$DMG"
    xcrun stapler validate "$DMG"
fi

echo "Done: $DMG"
echo "  version $VERSION ($NUMBER) · $(du -h "$DMG" | cut -f1 | tr -d ' ') · sha256 $(shasum -a 256 "$DMG" | cut -d' ' -f1)"
if [ -z "$PROFILE" ]; then
    echo "  not notarized: other Macs will refuse to open it"
fi
