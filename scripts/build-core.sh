#!/bin/sh
# Turns the Rust core into something Swift can import, on the Mac and on
# the iPhone.
#
#   1. cargo builds chjave-ffi as a static library (.a), once per system:
#      Apple silicon Macs, iPhones, and the iPhone simulator of those Macs.
#   2. uniffi-bindgen reads the Mac library and writes the Swift side of the
#      bridge: a Swift file, plus a C header that describes the library. The
#      same for every system.
#   3. xcodebuild wraps the libraries + header into one XCFramework, the
#      format Xcode expects for a prebuilt library.
#
#   scripts/build-core.sh          every system
#   scripts/build-core.sh --mac    the Mac only: faster, for work on the Mac app
#
# Result, both generated and never committed:
#   app/Packages/ChjaveCore/ChjaveFFI.xcframework
#   app/Packages/ChjaveCore/Sources/ChjaveCore/chjave_ffi.swift
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PACKAGE="$ROOT/app/Packages/ChjaveCore"
BUILD="$ROOT/target/bridge"
MAC="aarch64-apple-darwin"
TARGETS="$MAC aarch64-apple-ios aarch64-apple-ios-sim"
if [ "${1:-}" = "--mac" ]; then
    TARGETS="$MAC"
fi

# The oldest iOS the app runs on: the library must not call anything newer
# (the linker of the app otherwise misses symbols such as ___chkstk_darwin).
# No MACOSX_DEPLOYMENT_TARGET: it would apply to the macros cargo builds for
# this Mac too, which the linker of macOS 27 then writes unreadable.
export IPHONEOS_DEPLOYMENT_TARGET=18.0

cd "$ROOT"

echo "1/3  Rust core (release: $TARGETS)"
for target in $TARGETS; do
    rustup target list --installed | grep -qx "$target" || rustup target add "$target"
    cargo build --quiet --release --package chjave-ffi --target "$target"
done

echo "2/3  Swift bindings"
rm -rf "$BUILD"
mkdir -p "$BUILD/generated" "$BUILD/headers"
cargo run --quiet --package chjave-ffi --features bindgen --bin uniffi-bindgen -- \
    generate "target/$MAC/release/libchjave_ffi.dylib" \
    --language swift --out-dir "$BUILD/generated"
cp "$BUILD/generated/chjave_ffiFFI.h" "$BUILD/headers/"
# An XCFramework looks for a file named exactly module.modulemap.
cp "$BUILD/generated/chjave_ffiFFI.modulemap" "$BUILD/headers/module.modulemap"

echo "3/3  XCFramework"
rm -rf "$PACKAGE/ChjaveFFI.xcframework"
set --
for target in $TARGETS; do
    set -- "$@" -library "target/$target/release/libchjave_ffi.a" -headers "$BUILD/headers"
done
xcodebuild -create-xcframework "$@" -output "$PACKAGE/ChjaveFFI.xcframework" >/dev/null
mkdir -p "$PACKAGE/Sources/ChjaveCore"
cp "$BUILD/generated/chjave_ffi.swift" "$PACKAGE/Sources/ChjaveCore/chjave_ffi.swift"

echo "Done: $PACKAGE"
