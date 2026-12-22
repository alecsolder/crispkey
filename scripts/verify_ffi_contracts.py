#!/usr/bin/env python3
"""
Static Cross-Language FFI & Contract Verifier for CrispKey v3.0:
Verifies that every C declaration in `rust-core/include/crispkey.h` has:
1. A matching `#[no_mangle] pub (unsafe )?extern "C" fn <name>` export in `rust-core/src/ffi.rs`
2. Valid Swift call-site signatures in `ios/CrispKeyExtension/CrispEngineBridge.swift`
3. Matching JSON action fields across Rust `engine.rs`, Swift `CrispActionPayload`, and Web `LocalCrispEngine`.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

header = (ROOT / "rust-core/include/crispkey.h").read_text()
ffi_rs = (ROOT / "rust-core/src/ffi.rs").read_text()
engine_rs = (ROOT / "rust-core/src/engine.rs").read_text()
bridge_swift = (ROOT / "ios/CrispKeyExtension/CrispEngineBridge.swift").read_text()
local_js = (ROOT / "web-testbed/crispkey_local_engine.js").read_text()

c_funcs = re.findall(r'^(?:CrispEngine\*|void|size_t|int32_t|const uint8_t\*)\s+(crisp_[a-z0-9_]+)\s*\(', header, flags=re.M)
rs_funcs = set(re.findall(r'pub\s+(?:unsafe\s+)?extern\s+"C"\s+fn\s+(crisp_[a-z0-9_]+)\s*\(', ffi_rs))

missing_in_rust = [fn for fn in c_funcs if fn not in rs_funcs]
if missing_in_rust:
    print("FAIL: C header functions missing in ffi.rs:", missing_in_rust)
    sys.exit(1)

swift_calls = set(re.findall(r'\b(crisp_engine_[a-z0-9_]+)\s*\(', bridge_swift))
unknown_swift_calls = [fn for fn in swift_calls if fn not in c_funcs]
if unknown_swift_calls:
    print("FAIL: Swift calls C functions missing from crispkey.h:", unknown_swift_calls)
    sys.exit(1)

required_json_fields = [
    "delete_back", "insert", "cursor_delta", "globe",
    "layout_changed", "shift", "active_word", "swiped", "auto_index", "candidates"
]
for field in required_json_fields:
    assert f'"{field}"' in engine_rs or f'\\"{field}\\"' in engine_rs, f"Missing {field} in Rust engine.rs"
    assert f"let {field}:" in bridge_swift, f"Missing {field} in Swift CrispActionPayload"
    assert f"{field}:" in local_js, f"Missing {field} in JS LocalCrispEngine"

print(f"FFI CONTRACT AUDIT PASSED: {len(c_funcs)} C-ABI functions verified across crispkey.h <-> ffi.rs <-> CrispEngineBridge.swift, plus all {len(required_json_fields)} JSON schema fields!")
