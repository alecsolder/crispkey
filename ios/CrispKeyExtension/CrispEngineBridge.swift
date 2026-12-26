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
    let show_number_row: Bool
    let symbols_mode: Bool
    let one_handed: Int
    let word_count: Int
    let shift: String
    let keys: [CrispKeyCap]
}

struct CrispPaletteResponse: Decodable {
    let items: [String]
    let clipboard: [String]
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

/// Zero-copy Swift wrapper over the Rust `CrispEngine*` C FFI (`crispkey.h`).
/// Keeps total heap overhead <3 MB so iOS Jetsam (~50 MB cap) never kills the extension.
final class CrispEngineBridge {
    private var raw: OpaquePointer?
    private let decoder = JSONDecoder()

    init(showNumberRow: Bool = false) {
        self.raw = crisp_engine_new(showNumberRow)
    }

    deinit {
        if let ptr = raw {
            crisp_engine_free(ptr)
            raw = nil
        }
    }

    var wordCount: Int {
        guard let ptr = raw else { return 0 }
        return Int(crisp_engine_word_count(ptr))
    }

    func setNumberRow(_ enabled: Bool) {
        guard let ptr = raw else { return }
        crisp_engine_set_number_row(ptr, enabled)
    }

    func setAutocorrect(_ enabled: Bool) {
        guard let ptr = raw else { return }
        crisp_engine_set_autocorrect(ptr, enabled)
    }

    func setSwipeEnabled(_ enabled: Bool) {
        guard let ptr = raw else { return }
        crisp_engine_set_swipe_enabled(ptr, enabled)
    }

    func setResearchFlags(elliptical: Bool, dynamicTargets: Bool, retroactiveBeam: Bool) {
        guard let ptr = raw else { return }
        crisp_engine_set_research_flags(ptr, elliptical, dynamicTargets, retroactiveBeam)
    }

    func setOneHanded(_ mode: Int) {
        guard let ptr = raw else { return }
        crisp_engine_set_one_handed(ptr, UInt8(clamping: mode))
    }

    func addSnippet(trigger: String, expansion: String) {
        guard let ptr = raw, !trigger.isEmpty else { return }
        let tBytes = Array(trigger.utf8)
        let eBytes = Array(expansion.utf8)
        tBytes.withUnsafeBufferPointer { tBuf in
            eBytes.withUnsafeBufferPointer { eBuf in
                crisp_engine_add_snippet(ptr, tBuf.baseAddress, tBuf.count, eBuf.baseAddress, eBuf.count)
            }
        }
    }

    func syncContext(_ beforeCursor: String?) {
        guard let ptr = raw else { return }
        guard let text = beforeCursor, !text.isEmpty else {
            crisp_engine_sync_context(ptr, nil, 0)
            return
        }
        let bytes = Array(text.utf8)
        bytes.withUnsafeBufferPointer { buf in
            crisp_engine_sync_context(ptr, buf.baseAddress, buf.count)
        }
    }

    func learnWord(_ word: String) {
        guard let ptr = raw, !word.isEmpty else { return }
        let bytes = Array(word.utf8)
        bytes.withUnsafeBufferPointer { buf in
            crisp_engine_learn_word(ptr, buf.baseAddress, buf.count)
        }
    }

    func removeWord(_ word: String) {
        guard let ptr = raw, !word.isEmpty else { return }
        let bytes = Array(word.utf8)
        bytes.withUnsafeBufferPointer { buf in
            crisp_engine_remove_word(ptr, buf.baseAddress, buf.count)
        }
    }

    func exportDictWords(offset: Int = 0, limit: Int = 200) -> [String] {
        guard let ptr = raw else { return [] }
        let len = crisp_engine_export_dict_words(ptr, UInt32(max(0, offset)), UInt32(max(1, limit)))
        return decodeCurrentBuffer(ptr: ptr, len: len, as: [String].self) ?? []
    }

    func exportLayout() -> CrispLayoutSnapshot? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_export_layout_json(ptr)
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispLayoutSnapshot.self)
    }

    func onTap(
        xDown: CGFloat,
        yDown: CGFloat,
        driftNorm: CGFloat,
        timestampMs: UInt64,
        isLongPress: Bool
    ) -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_on_tap(
            ptr,
            Float(xDown),
            Float(yDown),
            Float(driftNorm),
            timestampMs,
            isLongPress
        )
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func onSwipe(normalizedPoints: [CGPoint], timestampMs: UInt64) -> CrispActionPayload? {
        guard let ptr = raw, normalizedPoints.count >= 3 else { return nil }
        var flat = [Float]()
        flat.reserveCapacity(normalizedPoints.count * 2)
        for pt in normalizedPoints {
            flat.append(Float(pt.x))
            flat.append(Float(pt.y))
        }
        let len = flat.withUnsafeBufferPointer { buf in
            crisp_engine_on_swipe(ptr, buf.baseAddress, normalizedPoints.count, timestampMs)
        }
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func acceptCandidate(slot: Int) -> CrispActionPayload? {
        guard let ptr = raw, slot >= 0 else { return nil }
        let len = crisp_engine_accept_candidate(ptr, UInt32(slot))
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func cycleLastWord() -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_cycle_last_word(ptr)
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func onBackspaceScrub(deltaXNorm: CGFloat) -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_on_backspace_scrub(ptr, Float(deltaXNorm))
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func onSpacebarTrackpad(deltaXNorm: CGFloat) -> Int {
        guard let ptr = raw else { return 0 }
        return Int(crisp_engine_on_spacebar_trackpad(ptr, Float(deltaXNorm)))
    }

    func wrapPair(open: String, close: String) -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let oBytes = Array(open.utf8)
        let cBytes = Array(close.utf8)
        let len = oBytes.withUnsafeBufferPointer { oBuf in
            cBytes.withUnsafeBufferPointer { cBuf in
                crisp_engine_wrap_pair(ptr, oBuf.baseAddress, oBuf.count, cBuf.baseAddress, cBuf.count)
            }
        }
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func undo() -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_undo(ptr)
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func redo() -> CrispActionPayload? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_redo(ptr)
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func exportPersonalLM() -> String? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_export_user_lm(ptr)
        guard len > 0, let base = crisp_engine_response_ptr(ptr) else { return nil }
        return String(bytes: UnsafeBufferPointer(start: base, count: len), encoding: .utf8)
    }

    func importPersonalLM(_ tsv: String) {
        guard let ptr = raw, !tsv.isEmpty else { return }
        let bytes = Array(tsv.utf8)
        bytes.withUnsafeBufferPointer { buf in
            crisp_engine_import_user_lm(ptr, buf.baseAddress, buf.count)
        }
    }

    func exportCalibrationTSV() -> String? {
        guard let ptr = raw else { return nil }
        let len = crisp_engine_export_calibration_tsv(ptr)
        guard len > 0, let base = crisp_engine_response_ptr(ptr) else { return nil }
        return String(bytes: UnsafeBufferPointer(start: base, count: len), encoding: .utf8)
    }

    func importCalibrationTSV(_ tsv: String) {
        guard let ptr = raw, !tsv.isEmpty else { return }
        let bytes = Array(tsv.utf8)
        bytes.withUnsafeBufferPointer { buf in
            crisp_engine_import_calibration_tsv(ptr, buf.baseAddress, buf.count)
        }
    }

    func searchPalette(query: String = "", category: String = "all", limit: Int = 80) -> CrispPaletteResponse? {
        guard let ptr = raw else { return nil }
        let qBytes = Array(query.utf8)
        let cBytes = Array(category.utf8)
        let len = qBytes.withUnsafeBufferPointer { qBuf in
            cBytes.withUnsafeBufferPointer { cBuf in
                crisp_engine_search_palette(
                    ptr,
                    qBuf.baseAddress,
                    qBuf.count,
                    cBuf.baseAddress,
                    cBuf.count,
                    UInt32(clamping: limit)
                )
            }
        }
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispPaletteResponse.self)
    }

    func insertPaletteItem(_ item: String) -> CrispActionPayload? {
        guard let ptr = raw, !item.isEmpty else { return nil }
        let bytes = Array(item.utf8)
        let len = bytes.withUnsafeBufferPointer { buf in
            crisp_engine_insert_palette_item(ptr, buf.baseAddress, buf.count)
        }
        return decodeCurrentBuffer(ptr: ptr, len: len, as: CrispActionPayload.self)
    }

    func pushClipboard(_ text: String) {
        guard let ptr = raw, !text.isEmpty else { return }
        let bytes = Array(text.utf8)
        bytes.withUnsafeBufferPointer { buf in
            crisp_engine_push_clipboard(ptr, buf.baseAddress, buf.count)
        }
    }

    private func decodeCurrentBuffer<T: Decodable>(ptr: OpaquePointer, len: Int, as type: T.Type) -> T? {
        guard len > 0, let base = crisp_engine_response_ptr(ptr) else { return nil }
        let data = Data(bytesNoCopy: UnsafeMutableRawPointer(mutating: base), count: len, deallocator: .none)
        return try? decoder.decode(T.self, from: data)
    }
}
