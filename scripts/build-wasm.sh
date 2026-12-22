#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR/rust-core"

rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/crispkey_core.wasm "$ROOT_DIR/web-testbed/crispkey_core.wasm"
ls -lh "$ROOT_DIR/web-testbed/crispkey_core.wasm"
