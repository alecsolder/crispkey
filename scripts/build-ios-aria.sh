#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ARIA_BIN="${ARIA_BIN:-/Users/alec/code/aria/target/aria}"
if [[ ! -x "$ARIA_BIN" ]]; then
  if command -v aria >/dev/null 2>&1; then
    ARIA_BIN="$(command -v aria)"
  else
    echo "Error: Aria compiler not found. Set ARIA_BIN or add 'aria' to PATH." >&2
    exit 1
  fi
fi

ENTRY="$ROOT_DIR/aria-core/crispkey_core.aria"
HEADER_OUT="$ROOT_DIR/aria-core/include/crispkey.h"
IOS_OUT="$ROOT_DIR/ios/lib/iphoneos/libcrispkey_core.a"
SIM_OUT="$ROOT_DIR/ios/lib/iphonesimulator/libcrispkey_core.a"

mkdir -p "$(dirname "$HEADER_OUT")" "$(dirname "$IOS_OUT")" "$(dirname "$SIM_OUT")"

echo "==> Running Aria test + coverage-guided fuzz suite..."
"$ARIA_BIN" test --fuzz "$ENTRY"

echo "==> Running Aria SMT + Tree Borrows formal state-machine verification..."
"$ARIA_BIN" test --verify "$ROOT_DIR/aria-core/state_model.aria"
"$ARIA_BIN" test --verify "$ROOT_DIR/aria-core/haptics_fsm.aria"

echo "==> Generating C header via aria bindgen --c..."
"$ARIA_BIN" bindgen --c --target aarch64-ios "$ENTRY" -o "$HEADER_OUT"

echo "==> Building libcrispkey_core.a for aarch64-ios (iOS 17.0+)..."
"$ARIA_BIN" build --lib --target aarch64-ios --min-ios 17.0 "$ENTRY" -o "$IOS_OUT"

echo "==> Building libcrispkey_core.a for aarch64-ios-sim (iOS 17.0+ Simulator)..."
"$ARIA_BIN" build --lib --target aarch64-ios-sim --min-ios 17.0 "$ENTRY" -o "$SIM_OUT"

ls -lh "$HEADER_OUT" "$IOS_OUT" "$SIM_OUT"
