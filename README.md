# CrispKey (Aria Core)

A fast, offline, privacy-first iOS keyboard powered by **[Aria](https://github.com/AriaFallah/a)** (`aria-core/`) with a thin native UIKit/CoreAnimation `UIInputViewController` shell (`ios/`).

## Architecture

- **`aria-core/`** — 100% pure Aria (`edition = "2026"`, zero external dependencies outside Aria `std`):
  - `lexicon.aria` + `corpus_words.aria` + `dict_data.aria`: 25,000+ word 20-byte POPCNT succinct trie (`u32::count_ones()`), contractions, bigrams, trigrams, and `::shortcode:` inline emoji expansion.
  - `calibration.aria`: Hierarchical Spatial Backoff + Rotational Dual Gaussian posture/travel-aware elliptical touch model (`#[no_panic]` + statically proved `requires idx < 26` / `ensures result < 3` contracts).
  - `layout.aria`: iPhone QWERTY/Symbols geometry + Anchored Dynamic Invisible Key-Target Resizing.
  - `decoder.aria`: Elliptical spatial beam search with transposition, missing/extra letter, adjacent-key, and missed-space recovery.
  - `context_lm.aria`: 2-word retroactive contextual beam disambiguation (`were going` → `we're going`, `its fine` → `it's fine`, `more then` → `more than`, etc.).
  - `swipe.aria`: Banded-DTW + corner-anchor continuous glide decoder.
  - `crispkey_core.aria`: Stateful `CrispEngine` + 21-function C-ABI (`#[export(c)]`) auto-exported to `aria-core/include/crispkey.h` via `aria bindgen --c`.
- **`ios/`** — Thin UIKit + CoreAnimation 120Hz `UIInputViewController` (`CrispKeyExtension`) & minimal playground host app (`CrispKeyHostApp`).
- **`scripts/build-ios-aria.sh`** — Runs `aria test`, regenerates `aria-core/include/crispkey.h`, and compiles `libcrispkey_core.a` (~901 KB) for both `aarch64-ios` and `aarch64-ios-sim`.

> The previous Rust v3 implementation is archived at git tag `rust-v3-archive`.

## Building for iPhone

```bash
# 1. Test, bindgen, and build Aria iOS static libraries
ARIA_BIN=/path/to/aria ./scripts/build-ios-aria.sh

# 2. Generate Xcode project and build
cd ios
xcodegen generate
xcodebuild -project CrispKey.xcodeproj -scheme CrispKey -configuration Release \
  -destination 'generic/platform=iOS' build
```

See [`ARIA_FEEDBACK.md`](./ARIA_FEEDBACK.md) for real-world language, compiler, and iOS FFI/UIKit feedback from porting CrispKey from Rust to Aria.
