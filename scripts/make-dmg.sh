#!/bin/sh
# Wraps an app in the disk image people open to install it: the app on the left,
# Applications on the right, the background of scripts/dmg/ behind them.
#
#   scripts/make-dmg.sh <Chjave.app> <out.dmg> <volume name>
#
# Only tools that come with macOS. Finder lays the window out, through AppleScript:
# the first run may ask to let the terminal control Finder.
#
# The background is drawn in design/board_installation.py (route A) and exported with:
#   python3 design/board_installation.py --export
set -eu

APP="$1"
DMG="$2"
VOLUME="$3"
HERE="$(cd "$(dirname "$0")" && pwd)"

# The window, in points: the size of the background. Icons are placed by their centre.
WIDTH=640
HEIGHT=400
ICON=128
APP_AT="176, 216"
APPLICATIONS_AT="464, 216"

MOUNT="/Volumes/$VOLUME"
if [ -d "$MOUNT" ]; then
    echo "$MOUNT is already open: eject it first." >&2
    exit 2
fi

WORK="$(mktemp -d)"
trap 'hdiutil detach -quiet "$MOUNT" 2>/dev/null || true; rm -rf "$WORK"' EXIT

STAGE="$WORK/stage"
mkdir -p "$STAGE/.background"
# ditto keeps the signature intact; cp can lose extended attributes.
ditto "$APP" "$STAGE/$(basename "$APP")"
# The shortcut people drag the app onto.
ln -s /Applications "$STAGE/Applications"
# One file, two sizes: Finder picks the sharp one on a Retina screen.
tiffutil -cathidpicheck "$HERE/dmg/background.png" "$HERE/dmg/background@2x.png" \
    -out "$STAGE/.background/background.tiff" 2>/dev/null

# A writable image first, so Finder can save the window settings in it.
hdiutil create -quiet -volname "$VOLUME" -srcfolder "$STAGE" -fs HFS+ -format UDRW \
    -size "$(( $(du -sm "$STAGE" | cut -f1) + 20 ))m" "$WORK/rw.dmg"
hdiutil attach -quiet -readwrite -noverify -noautoopen -mountpoint "$MOUNT" "$WORK/rw.dmg"

osascript <<EOF
tell application "Finder"
    tell disk "$VOLUME"
        open
        set current view of container window to icon view
        set toolbar visible of container window to false
        set statusbar visible of container window to false
        set pathbar visible of container window to false
        set sidebar width of container window to 0
        set bounds of container window to {200, 120, 200 + $WIDTH, 120 + $HEIGHT}
        set options to the icon view options of container window
        set arrangement of options to not arranged
        set icon size of options to $ICON
        set text size of options to 13
        set background picture of options to file ".background:background.tiff"
        set position of item "$(basename "$APP")" of container window to {$APP_AT}
        set position of item "Applications" of container window to {$APPLICATIONS_AT}
        close
        open
        update without registering applications
        delay 1
        close
    end tell
end tell
EOF

# Finder writes .DS_Store when it likes: wait for it.
i=0
while [ ! -f "$MOUNT/.DS_Store" ] && [ $i -lt 20 ]; do sleep 0.5; i=$((i + 1)); done
rm -rf "$MOUNT/.fseventsd"
sync
hdiutil detach -quiet "$MOUNT"

rm -f "$DMG"
hdiutil convert -quiet "$WORK/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$DMG"
