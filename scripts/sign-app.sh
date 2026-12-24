#!/bin/sh
# Signs Chjave.app, from the inside out: Sparkle's pieces and the command first,
# then the app.
#
#   scripts/sign-app.sh <Chjave.app> [identity]
#
# The identity is the name of a "Developer ID Application" certificate, or "-"
# (the default) for a signature that only this Mac accepts.
#
# codesign --deep would sign everything with the same options, and break the
# helpers Sparkle ships. So each one is signed by itself, in the order Sparkle's
# documentation gives: what is inside before what holds it.
#
# Chjave is not sandboxed: Sparkle's XPC services, made for sandboxed apps, are
# removed rather than signed. Less code shipped, less code to trust.
set -eu

APP="$1"
IDENTITY="${2:--}"
SPARKLE="$APP/Contents/Frameworks/Sparkle.framework"

if [ "$IDENTITY" = "-" ]; then
    # No hardened runtime here: with it, macOS loads only libraries signed by
    # the same team, and an ad hoc signature has no team. Sparkle would be
    # refused at launch. Only notarization needs it, and it needs an identity.
    set -- --force --sign -
else
    # --timestamp: Apple's clock signs the date too. Notarization asks for it.
    set -- --force --sign "$IDENTITY" --options runtime --timestamp
fi

if [ -d "$SPARKLE" ]; then
    rm -rf "$SPARKLE/Versions/B/XPCServices"
    codesign "$@" "$SPARKLE/Versions/B/Autoupdate"
    codesign "$@" "$SPARKLE/Versions/B/Updater.app"
    codesign "$@" "$SPARKLE"
fi
# The command the terminal and the browsers start. A program of its own, so it
# needs a signature of its own: Apple checks it like the app.
codesign "$@" --identifier app.mindlet.chjave.command "$APP/Contents/Helpers/chjave"
codesign "$@" "$APP"
codesign --verify --strict --deep "$APP"
