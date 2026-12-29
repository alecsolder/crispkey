import Foundation
import CoreGraphics

struct CrispKeyCap: Decodable {
    let kind: String
    let label: String
    let secondary: String?
    let x: CGFloat
    let y: CGFloat
    let w: CGFloat
    let h: CGFloat
}

struct CrispLayoutSnapshot: Decodable {
    let symbols_mode: Bool
    let word_count: Int
    let shift: String
    let keys: [CrispKeyCap]
}

struct CrispActionPayload: Decodable {
    let delete_back: Int
    let insert: String
    let cursor_delta: Int
    let globe: Bool
    let layout_changed: Bool
    let shift: String
    let active_word: String
    let swiped: Bool
    let auto_index: Int
    let candidates: [String]
    let posture: String?
    let debug_note: String?
}

/// Zero-copy Swift wrapper over the Aria `CrispEngine*` C FFI (`aria-core/include/crispkey.h`).
/// Keeps total heap overhead tiny so iOS Jetsam (~50 MB cap) never kills the extension.
final class CrispEngineBridge {
    private var raw: OpaquePointer?
    private let decoder = JSONDecoder()

    init() {
        self.raw = crispkey_create()
    }

    deinit {
        if let ptr = raw {
            crispkey_destroy(ptr)
            raw = nil
        }
    }

    var wordCount: Int {
        guard let ptr = raw else { return 0 }
        return Int(crispkey_word_count(ptr))
    }

    func setAutocorrect(_ enabled: Bool) {
        guard let ptr = raw else { return }
        crispkey_set_autocorrect(ptr, enabled)
    }

    func setSwipeEnabled(_ enabled: Bool) {
        guard let ptr = raw else { return }
        crispkey_set_swipe_enabled(ptr, enabled)
    }

    func setResearchFlags(elliptical: Bool, dynamicTargets: Bool, retroactiveBeam: Bool) {
        guard let ptr = raw else { return }
        crispkey_set_research_flags(ptr, elliptical, dynamicTargets, retroactiveBeam)
    }

    func syncContext(_ beforeCursor: String?) {
        guard let ptr = raw else { return }
        guard let text = beforeCursor, !text.isEmpty else {
            crispkey_sync_context(ptr, nil, 0)
            return
        }
        var bytes = Array(text.utf8)
        bytes.withUnsafeMutableBufferPointer { buf in
            crispkey_sync_context(ptr, buf.baseAddress, UInt(buf.count))
        }
    }

    func learnWord(_ word: String) {
        guard let ptr = raw, !word.isEmpty else { return }
        var bytes = Array(word.utf8)
        bytes.withUnsafeMutableBufferPointer { buf in
            crispkey_learn_word(ptr, buf.baseAddress, UInt(buf.count))
        }
    }

    func removeWord(_ word: String) {
        guard let ptr = raw, !word.isEmpty else { return }
        var bytes = Array(word.utf8)
        bytes.withUnsafeMutableBufferPointer { buf in
            crispkey_remove_word(ptr, buf.baseAddress, UInt(buf.count))
        }
    }

    func exportLayout() -> CrispLayoutSnapshot? {
        guard let ptr = raw else { return nil }
        return decodeBytes(crispkey_export_layout_json(ptr), as: CrispLayoutSnapshot.self)
    }

    func onTap(
        xDown: CGFloat,
        yDown: CGFloat,
        driftNorm: CGFloat,
        timestampMs: UInt64,
        isLongPress: Bool
    ) -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let res = crispkey_on_tap(
            ptr,
            Float(xDown),
            Float(yDown),
            Float(driftNorm),
            timestampMs,
            isLongPress
        )
        return decodeBytes(res, as: CrispActionPayload.self)
    }

    func onSwipe(normalizedPoints: [CGPoint], timestampMs: UInt64) -> CrispActionPayload? {
        guard let ptr = raw, normalizedPoints.count >= 3 else { return nil }
        var flat = [Float]()
        flat.reserveCapacity(normalizedPoints.count * 2)
        for pt in normalizedPoints {
            flat.append(Float(pt.x))
            flat.append(Float(pt.y))
        }
        let res = flat.withUnsafeMutableBufferPointer { buf in
            crispkey_on_swipe(ptr, buf.baseAddress, UInt(normalizedPoints.count), timestampMs)
        }
        return decodeBytes(res, as: CrispActionPayload.self)
    }

    func acceptCandidate(slot: Int) -> CrispActionPayload? {
        guard let ptr = raw, slot >= 0 else { return nil }
        return decodeBytes(crispkey_accept_candidate(ptr, UInt(slot)), as: CrispActionPayload.self)
    }

    func cycleLastWord() -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        return decodeBytes(crispkey_cycle_last_word(ptr), as: CrispActionPayload.self)
    }

    func onBackspaceScrub(deltaXNorm: CGFloat) -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        return decodeBytes(crispkey_on_backspace_scrub(ptr, Float(deltaXNorm)), as: CrispActionPayload.self)
    }

    func onSpacebarTrackpad(deltaXNorm: CGFloat) -> Int {
        guard let ptr = raw else { return 0 }
        return Int(crispkey_on_spacebar_trackpad(ptr, Float(deltaXNorm)))
    }

    func exportPersonalLM() -> String? {
        guard let ptr = raw else { return nil }
        return decodeString(crispkey_export_user_lm(ptr))
    }

    func importPersonalLM(_ tsv: String) {
        guard let ptr = raw, !tsv.isEmpty else { return }
        var bytes = Array(tsv.utf8)
        bytes.withUnsafeMutableBufferPointer { buf in
            crispkey_import_user_lm(ptr, buf.baseAddress, UInt(buf.count))
        }
    }

    func exportCalibrationTSV() -> String? {
        guard let ptr = raw else { return nil }
        return decodeString(crispkey_export_calibration_tsv(ptr))
    }

    func importCalibrationTSV(_ tsv: String) {
        guard let ptr = raw, !tsv.isEmpty else { return }
        var bytes = Array(tsv.utf8)
        bytes.withUnsafeMutableBufferPointer { buf in
            crispkey_import_calibration_tsv(ptr, buf.baseAddress, UInt(buf.count))
        }
    }

    func resetCalibration() {
        guard let ptr = raw else { return }
        crispkey_reset_calibration(ptr)
    }

    enum HapticFsmEvent: UInt8 {
        case windowAttached = 0
        case detachedOrResign = 1
        case hostActive = 2
        case serverReset = 3
        case playError = 4
        case rebuildOk = 5
        case enable = 6
        case disable = 7
        case coreAvailable = 8
        case coreUnavailable = 9
    }

    enum HapticFsmCommand: UInt8 {
        case none = 0
        case fireCore = 1
        case rebuildAndFire = 2
        case fallbackAndRebuild = 3
    }

    @discardableResult
    func hapticsEvent(_ event: HapticFsmEvent) -> HapticFsmCommand {
        guard let ptr = raw else { return .none }
        let code = crispkey_haptics_event(ptr, event.rawValue)
        return HapticFsmCommand(rawValue: code) ?? .none
    }

    func requestHaptic(idleSecs: UInt8) -> HapticFsmCommand {
        guard let ptr = raw else { return .none }
        let code = crispkey_haptics_request(ptr, idleSecs)
        return HapticFsmCommand(rawValue: code) ?? .none
    }

    private func decodeString(_ bytes: CrispBytes) -> String? {
        guard bytes.len > 0, let base = bytes.ptr else { return nil }
        return String(bytes: UnsafeBufferPointer(start: base, count: Int(bytes.len)), encoding: .utf8)
    }

    private func decodeBytes<T: Decodable>(_ bytes: CrispBytes, as type: T.Type) -> T? {
        guard bytes.len > 0, let base = bytes.ptr else { return nil }
        let data = Data(bytesNoCopy: base, count: Int(bytes.len), deallocator: .none)
        return try? decoder.decode(T.self, from: data)
    }
}
