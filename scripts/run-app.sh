#!/bin/sh
# Builds everything and opens the Mac app.
#
#   1. scripts/build-core.sh   Rust core → Swift package, and the command
#   2. xcodegen                app/project.yml → Chjave.xcodeproj
#   3. xcodebuild              compiles the app
#   4. open                    launches it
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

"$ROOT/scripts/build-core.sh" --mac

cd "$ROOT/app"
echo "Xcode project"
xcodegen generate --quiet
echo "Mac app"
xcodebuild -project Chjave.xcodeproj -scheme Chjave -configuration Debug \
    -destination "platform=macOS,arch=arm64" -derivedDataPath build -quiet build

# Quit the copy that is already running, if any, and wait until it is gone:
# macOS refuses to open an app that is still closing.
if pkill -x Chjave 2>/dev/null; then
    while pgrep -x Chjave >/dev/null; do sleep 0.1; done
fi
open build/Build/Products/Debug/Chjave.app
echo "Chjave is open."
