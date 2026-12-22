#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR/rust-core"

echo "==> Adding iOS Rust targets..."
rustup target add aarch64-apple-ios aarch64-apple-ios-sim

echo "==> Building release staticlib for physical iPhone (aarch64-apple-ios)..."
cargo build --release --target aarch64-apple-ios

echo "==> Building release staticlib for iOS Simulator (aarch64-apple-ios-sim)..."
cargo build --release --target aarch64-apple-ios-sim

mkdir -p "$ROOT_DIR/ios/lib/iphoneos" "$ROOT_DIR/ios/lib/iphonesimulator"
cp target/aarch64-apple-ios/release/libcrispkey_core.a "$ROOT_DIR/ios/lib/iphoneos/libcrispkey_core.a"
cp target/aarch64-apple-ios-sim/release/libcrispkey_core.a "$ROOT_DIR/ios/lib/iphonesimulator/libcrispkey_core.a"

echo "==> Static libraries ready:"
ls -lh "$ROOT_DIR/ios/lib/iphoneos/libcrispkey_core.a" "$ROOT_DIR/ios/lib/iphonesimulator/libcrispkey_core.a"

if command -v xcodegen >/dev/null 2>&1; then
  echo "==> Generating CrispKey.xcodeproj via XcodeGen..."
  (cd "$ROOT_DIR/ios" && xcodegen generate)
else
  echo "Tip: 'brew install xcodegen && (cd ios && xcodegen generate)' to generate CrispKey.xcodeproj"
fi
