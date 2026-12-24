#!/bin/sh
# Turns the Rust core into something Swift can import.
#
#   1. cargo builds chjave-ffi as a static library (.a).
#   2. uniffi-bindgen reads that library and writes the Swift side of the
#      bridge: a Swift file, plus a C header that describes the library.
#   3. xcodebuild wraps library + header into an XCFramework, the format
#      Xcode expects for a prebuilt library.
#
# Result, both generated and never committed:
#   app/Packages/ChjaveCore/ChjaveFFI.xcframework
#   app/Packages/ChjaveCore/Sources/ChjaveCore/chjave_ffi.swift
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PACKAGE="$ROOT/app/Packages/ChjaveCore"
TARGET="aarch64-apple-darwin" # Apple silicon Macs. Intel and iPhone come later.
BUILD="$ROOT/target/bridge"

cd "$ROOT"

echo "1/3  Rust core (release, $TARGET)"
cargo build --quiet --release --package chjave-ffi --target "$TARGET"

echo "2/3  Swift bindings"
rm -rf "$BUILD"
mkdir -p "$BUILD/generated" "$BUILD/headers"
cargo run --quiet --package chjave-ffi --features bindgen --bin uniffi-bindgen -- \
    generate "target/$TARGET/release/libchjave_ffi.dylib" \
    --language swift --out-dir "$BUILD/generated"
cp "$BUILD/generated/chjave_ffiFFI.h" "$BUILD/headers/"
# An XCFramework looks for a file named exactly module.modulemap.
cp "$BUILD/generated/chjave_ffiFFI.modulemap" "$BUILD/headers/module.modulemap"

echo "3/3  XCFramework"
rm -rf "$PACKAGE/ChjaveFFI.xcframework"
xcodebuild -create-xcframework \
    -library "target/$TARGET/release/libchjave_ffi.a" \
    -headers "$BUILD/headers" \
    -output "$PACKAGE/ChjaveFFI.xcframework" >/dev/null
mkdir -p "$PACKAGE/Sources/ChjaveCore"
cp "$BUILD/generated/chjave_ffi.swift" "$PACKAGE/Sources/ChjaveCore/chjave_ffi.swift"

echo "Done: $PACKAGE"
