#!/bin/sh
# Builds the version of Chjave that gets installed: a release build, in a disk image.
#
#   1. scripts/build-core.sh   Rust core → Swift package
#   2. xcodegen                app/project.yml → Chjave.xcodeproj
#   3. xcodebuild              compiles the app, Release configuration
#   4. codesign                signs it (see below)
#   5. hdiutil                 wraps it in dist/Chjave-<version>.dmg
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
#                            Example: "Developer ID Application: SAS Mindlet (ABCDE12345)"
#                            The app is then signed for every Mac.
#
#   CHJAVE_NOTARY_PROFILE    The name of a keychain profile made once with:
#                            xcrun notarytool store-credentials <name>
#                            The disk image is then sent to Apple, and the answer
#                            is stapled to it. Needs CHJAVE_SIGN_IDENTITY.
#
# Nothing is published: the result stays in dist/.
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

"$ROOT/scripts/build-core.sh"

cd "$APP_DIR"
echo "Xcode project"
xcodegen generate --quiet

echo "Mac app (release)"
xcodebuild -project Chjave.xcodeproj -scheme Chjave -configuration Release \
    -destination "platform=macOS,arch=arm64" -derivedDataPath "$BUILD" -quiet build

APP="$BUILD/Build/Products/Release/Chjave.app"
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
NUMBER="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP/Contents/Info.plist")"

echo "Signature"
if [ "$IDENTITY" = "-" ]; then
    codesign --force --sign - --options runtime "$APP"
    echo "  ad hoc: this build runs on this Mac only"
else
    # --timestamp: Apple's clock signs the date too. Notarization asks for it.
    codesign --force --sign "$IDENTITY" --options runtime --timestamp "$APP"
    echo "  $IDENTITY"
fi
codesign --verify --strict "$APP"

echo "Disk image"
DMG="$DIST/Chjave-$VERSION.dmg"
STAGE="$BUILD/dmg"
rm -rf "$STAGE" "$DMG"
mkdir -p "$STAGE" "$DIST"
# ditto keeps the signature intact; cp can lose extended attributes.
ditto "$APP" "$STAGE/Chjave.app"
# The shortcut people drag the app onto.
ln -s /Applications "$STAGE/Applications"
hdiutil create -quiet -volname "Chjave $VERSION" -srcfolder "$STAGE" -fs HFS+ -format UDZO "$DMG"
rm -rf "$STAGE"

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
