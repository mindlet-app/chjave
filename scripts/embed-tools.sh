#!/bin/sh
# Puts in Chjave.app what it carries besides itself. Xcode runs it at each
# build of the Mac app, before it signs it (see app/project.yml).
#
#   Contents/Helpers/chjave                  the command, from scripts/build-core.sh
#   Contents/Resources/browser-extension     the extension, from browser/extension
#
# Not in Contents/MacOS: "chjave" and "Chjave" would be the same file there.
#
# The command is signed here with the identity of the build, because the
# signature of the app covers it. scripts/sign-app.sh signs both again for a
# release.
set -eu

CONTENTS="$BUILT_PRODUCTS_DIR/$CONTENTS_FOLDER_PATH"
PROGRAM="$SRCROOT/Helpers/chjave"
HELPER="$CONTENTS/Helpers/chjave"

if [ ! -x "$PROGRAM" ]; then
    echo "error: $PROGRAM is missing. Run scripts/build-core.sh --mac first." >&2
    exit 1
fi
if [ ! -e "$HELPER" ] || [ "$PROGRAM" -nt "$HELPER" ]; then
    mkdir -p "$CONTENTS/Helpers"
    # Removed first: see the end of scripts/build-core.sh.
    rm -f "$HELPER"
    cp "$PROGRAM" "$HELPER"
    codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" --identifier app.mindlet.chjave.command "$HELPER"
fi

mkdir -p "$CONTENTS/Resources/browser-extension"
rsync -a --delete --exclude .DS_Store \
    "$SRCROOT/../browser/extension/" "$CONTENTS/Resources/browser-extension/"
