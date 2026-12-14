#!/bin/sh
# The app's native library: the engine (vendor/piquito, whose encoder runs
# on the Neural Engine through npu/ane.m), and the Rust core the desktop
# app shares (src-tauri's library; src/ios.rs is its C side), cross-built for
# iOS devices and the Simulator into build/PiquitoCore.xcframework, with
# Core/include's header and module map, which the Xcode project links and
# Swift imports as PiquitoCore.
#
#   ios/native.sh [debug]
#
# Rust needs the targets once:
# rustup target add aarch64-apple-ios aarch64-apple-ios-sim
set -eu
here=$(cd "$(dirname "$0")" && pwd)
profile=${1:-release}
export IPHONEOS_DEPLOYMENT_TARGET=18.0  # the app's (Piquito.xcodeproj)
args=""
for t in aarch64-apple-ios aarch64-apple-ios-sim; do
  # a static library keeps its symbols for the app's link, whatever the
  # release profile strips from the desktop's binaries
  cargo rustc --manifest-path "$here/../src-tauri/Cargo.toml" --lib --crate-type staticlib \
    --target $t $([ "$profile" = release ] && echo --release) -- -C strip=none
  args="$args -library $here/../src-tauri/target/$t/$profile/libpiquito_app.a -headers $here/Core/include"
done
rm -rf "$here/build/PiquitoCore.xcframework"
xcodebuild -create-xcframework $args -output "$here/build/PiquitoCore.xcframework" >/dev/null
echo "ios/native.sh: build/PiquitoCore.xcframework ($profile)"
