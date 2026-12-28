# Aria Real-World Feedback — Porting CrispKey (iOS Keyboard Engine) from Rust to Aria

We rewrote **CrispKey** — a real, daily-driven iPhone 17 Pro Max custom keyboard extension (`UIInputViewController`) with a 25,000+ word POPCNT succinct trie, posture- and travel-aware elliptical Gaussian touch model, anchored dynamic invisible key-target resizing, 2-word retroactive contextual beam decoder, and Banded-DTW swipe decoder — from Rust (`rust-core/`) into **Aria 0.2.12** (`aria-core/`, `edition = "2026"`), zero external dependencies outside `std`.

Everything compiled, passed unit tests, generated its C header via `aria bindgen --c`, linked into an iOS `.appex` (`1.1 MB` total signed extension binary; `901 KB` Aria staticlib vs ~6 MB in Rust!), and built cleanly for both `aarch64-ios` and `aarch64-ios-sim`.

---

## Things That Were Genuinely Awesome

1. **Zero-LLVM iOS cross-compilation just works out of the box.**
   - `aria build --lib --target aarch64-ios --min-ios 17.0` and `--target aarch64-ios-sim` produced valid Mach-O arm64 archives (`PLATFORM_IOS` / `PLATFORM_IOSSIMULATOR`, `DarwinPcs` ABI) in ~1–2 seconds with no Xcode toolchain setup or `rustup target add` dance.
   - Total signed `CrispKeyExtension` binary dropped to **1.1 MB** (`libcrispkey_core.a` = **901 KB** including 25,000+ embedded dictionary words).

2. **`aria bindgen --c` eliminated an entire class of manual FFI maintenance.**
   - Previously we maintained a hand-written C header (`crispkey.h`) + a Python contract-verification script (`verify_ffi_contracts.py`) to catch Rust/C drift.
   - `aria bindgen --c --target aarch64-ios crispkey_core.aria -o include/crispkey.h` produced a spotless 47-line header directly from `#[export(c)]`.

3. **Compile-time `E1114` raw-pointer soundness enforcement on FFI boundaries.**
   - Aria refused to compile non-`unsafe` `#[export(c)]` functions that dereferenced caller-supplied `Ptr<T>` handles (`error[E1114]: uses a raw pointer from its caller, but is not unsafe`).
   - Even Rust doesn't enforce this by default (only a Clippy lint). Catching unsound safe FFI wrappers at compile time with a clear diagnostic is a standout feature.

4. **Static `#[no_panic]` + `requires` / `ensures` contract verification worked on real hot-path math.**
   - We annotated `ThumbCalibrator::elliptical_log_prob` (called on every keycap on every tap) with `#[no_panic]` + `requires idx < 26` and `HandPosture::idx` with `#[no_panic]` + `ensures result < 3`.
   - The compiler verified **zero panics and zero unproven bounds checks** across `self.key_models[p][idx]` statically! The error messages telling us exactly which helper lacked `#[no_panic]` or which index needed a check were super actionable.

5. **`apps/computa/ios/` is seriously impressive.**
   - Seeing a full native iOS UIKit app written 100% in Aria (via `libs/objc2`, `libs/objc2_ui_kit`, `libs/objc2_foundation`, `libs/objc2_quartz_core`) — and using the `build-library.sh` single-relocatable-object linking pattern — proved Aria on iOS is way beyond toy demos.

6. **Diagnostic quality is unusually good for a young compiler.**
   - `E0303` (`this let may bind a borrow, so it needs its type written`), `E0550` (`global struct holds &str, a local type`), `E0507`, `E0307`, and `tip: every build is optimized` (when we passed `--release`) made fixing all ~120 KB of freshly ported code take only two quick compiler passes.

---

## Paper Cuts & Suggestions

1. **Opaque FFI handle boxing ergonomics (`Box::into_raw` / `Box::from_raw` equivalent).**
   - To heap-allocate and return an opaque `Ptr<CrispEngine>` across C FFI, we had to write:
     ```aria
     let raw = heap.raw_alloc(size_of::<CrispEngine>(), align_of::<CrispEngine>());
     let p = raw.cast::<CrispEngine>();
     unsafe { p.store(CrispEngine::new(heap)); }
     ```
     and manually pair `engine.drop_in_place()` + `raw_free(...)` in `crispkey_destroy`.
   - Providing `Box::into_raw` / `Box::from_raw` (or a small `std::ffi::OpaqueBox` / `ffi_alloc` helper) would make the #1 C-library pattern much less error-prone.

2. **`aria bindgen --c` emits `uintptr_t` for `usize` and `uint8_t *` (non-const) for read-only `Ptr<u8>`.**
   - In Swift interop via a C bridging header:
     - `uintptr_t` imports as `UInt`, whereas Swift's `Array.count` / `BufferPointer.count` is `Int` (requiring `UInt(buf.count)` casts on every FFI call). Emitting `size_t` for `usize` (or supporting a `size_t` alias) would feel more idiomatic in C and C++.
     - Since `Ptr<T>` has no `const` distinction, read-only byte slices (`sync_context`, `learn_word`, `on_swipe`) emit `uint8_t *` / `float *` instead of `const uint8_t *` / `const float *`, forcing Swift callers to use `var` + `withUnsafeMutableBufferPointer` even for read-only strings/arrays. A `ConstPtr<T>` or `#[const_ptr]` hint for C bindgen would make C/Swift consumers much cleaner.

3. **Float range facts in static `requires` contracts.**
   - We initially wrote `requires base_sx > 0.001 && base_sy > 0.001` on `elliptical_log_prob`, and guarded the call site with `let sx = if self.sigma_x > 0.001 { self.sigma_x } else { 0.056 };`.
   - The modular range prover couldn't prove the `f32` post-branch range (`not proved by modular range facts`), whereas integer contracts (`requires idx < 26`, `ensures result < 3`) proved immediately. Supporting basic float-literal guards (or noting in the diagnostic that static `requires` currently tracks integer intervals) would save guesswork.

4. **Method call on `unsafe { ptr.get_mut() }` expression (`E0307`).**
   - `unsafe { engine.get_mut() }.set_autocorrect(enabled);` failed with `E0307: not a mutable place`, requiring a temporary `let eng = unsafe { engine.get_mut() }; eng.set_autocorrect(enabled);`. Minor ergonomics papercut when writing thin FFI trampolines.

5. **Pure-Aria iOS App Extensions (`.appex` / `UIInputViewController`).**
   - After inspecting `apps/computa/ios/`, we looked at whether `CrispKeyExtension` itself could be 100% Aria via `objc2_ui_kit` too. Two gaps currently block a pure-Aria `.appex`:
     1. **Extension entry point:** iOS `.appex` targets use `NSExtensionMain` + `NSExtensionPrincipalClass` in `Info.plist`, which instantiates the ObjC principal class *before* any Aria `main()` runs — so there needs to be a supported way to run a static initializer (`__attribute__((constructor))` / ObjC `+load`) to register an Aria `objc2` subclass before `NSExtensionMain` looks it up.
     2. **`objc2_ui_kit` coverage & standalone packaging:** `UIInputViewController` and `UITextDocumentProxy` aren't in the generated UIKit subset yet, and `libs/objc2*` live inside the monorepo rather than as an external package dependency for third-party repos like `crispkey`.
   - Keeping the UI shell as thin Swift + Aria `aria-core` staticlib worked seamlessly as a hybrid in the meantime!

6. **Minor discovery friction:**
   - `null_ptr::<T>()` is a free function rather than `Ptr::null()` (easy once found in `std/core/prelude.aria`, might be nice to mention in a quick C-FFI cheat sheet or suggest in `E0207`).
   - `#[derive(Copy, Clone)]` + `&static str` on structs stored in `const` arrays (`RetroRule`) took a moment to spot because `&str` in a struct is treated as a local borrow type (`E0550`), which actually makes total sense once you understand Aria's local/global region split.

---

## Bottom Line

Porting a real ~4,000-line Rust engine with bit-packed tries, 2D covariance math, DTW swipe decoding, and strict iOS memory/latency constraints into Aria took one session, shrank the iOS binary dramatically, caught real soundness/bounds properties statically, and worked on the first test run once the compiler was happy. Really impressive language!
