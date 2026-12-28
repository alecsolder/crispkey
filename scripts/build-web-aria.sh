#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ARIA_BIN="${ARIA_BIN:-/Users/alec/code/aria/target/aria}"
OUT_JS="${1:-/Users/alec/code/home/sites/typing/crispkey_aria.mjs}"

mkdir -p "$(dirname "$OUT_JS")"
echo "==> Compiling Aria core directly to ES2022 JS ($OUT_JS)..."
"$ARIA_BIN" build --target js "$ROOT_DIR/aria-core/web_entry.aria" -o "$OUT_JS"
ls -lh "$OUT_JS"
