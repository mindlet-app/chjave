#!/bin/sh
# Builds the iPhone app for TestFlight, for the testers of the team.
#
#   1. scripts/build-core.sh   Rust core → Swift package
#   2. xcodegen                app/project.yml → Chjave.xcodeproj
#   3. xcodebuild archive      compiles the app and AutoFill, Release configuration
#   4. xcodebuild export       signs them for App Store Connect
#
#   scripts/testflight.sh             stops there: dist/testflight/Chjave.ipa
#   scripts/testflight.sh --upload    sends it to App Store Connect
#
# Signing. Xcode does it with the account of Mindlet's team (Xcode › Settings ›
# Accounts): it registers the identifiers of docs/ios.md and makes the profiles the
# first time. The certificate for the store stays at Apple.
#
# Before each upload, CURRENT_PROJECT_VERSION goes up by one in app/project.yml, for
# ChjaveMobile and ChjaveAutoFill: App Store Connect takes a number only once.
#
# Encryption. Info.plist says nothing of it, so App Store Connect asks for each build:
# standard algorithms, beside those of iOS. ITSAppUsesNonExemptEncryption, without the
# code Apple gives once it has approved a document, makes it refuse the build.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUILD="$ROOT/app/build-release"
DIST="$ROOT/dist/testflight"
ARCHIVE="$BUILD/ChjaveMobile.xcarchive"
OPTIONS="$BUILD/testflight.plist"
case "${1:-}" in
    "") DESTINATION=export ;;
    --upload) DESTINATION=upload ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
esac

"$ROOT/scripts/build-core.sh"

cd "$ROOT/app"
echo "Xcode project"
xcodegen generate --quiet

echo "iPhone app (release)"
xcodebuild -project Chjave.xcodeproj -scheme ChjaveMobile -configuration Release \
    -destination "generic/platform=iOS" -derivedDataPath "$BUILD" -archivePath "$ARCHIVE" \
    -allowProvisioningUpdates -quiet archive

APP="$ARCHIVE/Products/Applications/Chjave.app"
VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Info.plist")"
NUMBER="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP/Info.plist")"

# Testers of the team only: this build can go neither to other testers nor to the
# App Store. Without it, the choice would be made on the site, once for each build.
mkdir -p "$DIST"
cat > "$OPTIONS" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>method</key><string>app-store-connect</string>
	<key>destination</key><string>$DESTINATION</string>
	<key>teamID</key><string>H852PCKRZ7</string>
	<key>signingStyle</key><string>automatic</string>
	<key>testFlightInternalTestingOnly</key><true/>
	<key>manageAppVersionAndBuildNumber</key><false/>
</dict>
</plist>
PLIST

echo "Signature ($DESTINATION)"
xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$DIST" \
    -exportOptionsPlist "$OPTIONS" -allowProvisioningUpdates -quiet

if [ "$DESTINATION" = upload ]; then
    echo "Sent: $VERSION ($NUMBER). App Store Connect takes a few minutes to prepare it."
else
    echo "Done: $DIST/Chjave.ipa, $VERSION ($NUMBER). Nothing was sent."
fi
