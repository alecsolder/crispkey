//! C & WebAssembly FFI exports (`#[no_mangle] pub extern "C"`).

use crate::engine::CrispEngine;

#[no_mangle]
pub extern "C" fn crisp_alloc(size: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(size);
    let ptr = buf.as_mut_ptr();
    core::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` and `size` must match a prior `crisp_alloc(size)` call.
#[no_mangle]
pub unsafe extern "C" fn crisp_dealloc(ptr: *mut u8, size: usize) {
    if !ptr.is_null() && size > 0 {
        drop(Vec::from_raw_parts(ptr, 0, size));
    }
}

#[no_mangle]
pub extern "C" fn crisp_engine_new(show_number_row: bool) -> *mut CrispEngine {
    Box::into_raw(Box::new(CrispEngine::new(show_number_row)))
}

/// # Safety
/// `engine` must be a valid pointer returned by `crisp_engine_new` or null.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_free(engine: *mut CrispEngine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_word_count(engine: *const CrispEngine) -> usize {
    engine.as_ref().map_or(0, |e| e.word_count())
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_set_number_row(engine: *mut CrispEngine, enabled: bool) {
    if let Some(eng) = engine.as_mut() {
        eng.set_number_row(enabled);
    }
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_set_autocorrect(engine: *mut CrispEngine, enabled: bool) {
    if let Some(eng) = engine.as_mut() {
        eng.set_autocorrect(enabled);
    }
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_set_swipe_enabled(engine: *mut CrispEngine, enabled: bool) {
    if let Some(eng) = engine.as_mut() {
        eng.set_swipe_enabled(enabled);
    }
}

/// Toggle the 3 research upgrades individually (elliptical touch model, anchored dynamic targets,
/// and 2-word retroactive contextual beam decoding).
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_set_research_flags(
    engine: *mut CrispEngine,
    elliptical: bool,
    dynamic_targets: bool,
    retroactive_beam: bool,
) {
    if let Some(eng) = engine.as_mut() {
        eng.set_research_flags(elliptical, dynamic_targets, retroactive_beam);
    }
}

/// # Safety
/// `engine` must be valid (`mode`: 0 = Full, 1 = Left-Docked, 2 = Right-Docked).
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_set_one_handed(engine: *mut CrispEngine, mode: u8) {
    if let Some(eng) = engine.as_mut() {
        eng.set_one_handed(mode);
    }
}

/// # Safety
/// `engine` must be valid, and string pointers must be valid UTF-8.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_add_snippet(
    engine: *mut CrispEngine,
    trig_ptr: *const u8,
    trig_len: usize,
    exp_ptr: *const u8,
    exp_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if trig_ptr.is_null() || exp_ptr.is_null() || trig_len == 0 {
        return;
    }
    let t_slice = core::slice::from_raw_parts(trig_ptr, trig_len);
    let e_slice = core::slice::from_raw_parts(exp_ptr, exp_len);
    if let (Ok(t), Ok(e)) = (core::str::from_utf8(t_slice), core::str::from_utf8(e_slice)) {
        eng.add_snippet(t, e);
    }
}

/// # Safety
/// `engine` must be valid, and `(utf8_ptr, utf8_len)` must be valid UTF-8 bytes if `utf8_len > 0`.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_sync_context(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if utf8_ptr.is_null() || utf8_len == 0 {
        eng.sync_context("");
        return;
    }
    let slice = core::slice::from_raw_parts(utf8_ptr, utf8_len);
    if let Ok(s) = core::str::from_utf8(slice) {
        eng.sync_context(s);
    }
}

/// # Safety
/// `engine` must be valid, and `(utf8_ptr, utf8_len)` must be valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_learn_word(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if utf8_ptr.is_null() || utf8_len == 0 {
        return;
    }
    let slice = core::slice::from_raw_parts(utf8_ptr, utf8_len);
    if let Ok(s) = core::str::from_utf8(slice) {
        eng.learn_word(s);
    }
}

/// # Safety
/// `engine` must be valid, and `(utf8_ptr, utf8_len)` must be valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_remove_word(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if utf8_ptr.is_null() || utf8_len == 0 {
        return;
    }
    let slice = core::slice::from_raw_parts(utf8_ptr, utf8_len);
    if let Ok(s) = core::str::from_utf8(slice) {
        eng.remove_word(s);
    }
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_export_dict_words(
    engine: *mut CrispEngine,
    offset: u32,
    limit: u32,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.export_dict_words_json(offset as usize, limit as usize).len()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_on_tap(
    engine: *mut CrispEngine,
    x_down: f32,
    y_down: f32,
    drift_norm: f32,
    timestamp_ms: u64,
    is_long_press: bool,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.on_tap(x_down, y_down, drift_norm, timestamp_ms, is_long_press)
        .len()
}

/// Decode a continuous swipe path given interleaved `[x0, y0, x1, y1, ...]` normalized floats.
///
/// # Safety
/// `engine` must be valid and `xy_pairs_ptr` must point to `2 * point_count` valid `f32` values.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_on_swipe(
    engine: *mut CrispEngine,
    xy_pairs_ptr: *const f32,
    point_count: usize,
    timestamp_ms: u64,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    if xy_pairs_ptr.is_null() || point_count < 3 {
        return 0;
    }
    let raw_floats = core::slice::from_raw_parts(xy_pairs_ptr, point_count * 2);
    let mut pts = Vec::with_capacity(point_count);
    for chunk in raw_floats.chunks_exact(2) {
        pts.push((chunk[0], chunk[1]));
    }
    eng.on_swipe(&pts, timestamp_ms).len()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_accept_candidate(
    engine: *mut CrispEngine,
    slot_index: u32,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.accept_candidate(slot_index as usize).len()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_cycle_last_word(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.cycle_last_word().len()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_on_backspace_scrub(
    engine: *mut CrispEngine,
    delta_x_norm: f32,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.on_backspace_scrub(delta_x_norm).len()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_on_spacebar_trackpad(
    engine: *mut CrispEngine,
    delta_x_norm: f32,
) -> i32 {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.on_spacebar_trackpad(delta_x_norm)
}

/// Wrap active/swiped token in `(open, close)` or insert paired delimiters with cursor step-in.
///
/// # Safety
/// `engine` must be valid; UTF-8 pointers must be valid when lengths > 0.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_wrap_pair(
    engine: *mut CrispEngine,
    open_ptr: *const u8,
    open_len: usize,
    close_ptr: *const u8,
    close_len: usize,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    let o = if open_ptr.is_null() || open_len == 0 {
        ""
    } else {
        core::str::from_utf8(core::slice::from_raw_parts(open_ptr, open_len)).unwrap_or("")
    };
    let c = if close_ptr.is_null() || close_len == 0 {
        ""
    } else {
        core::str::from_utf8(core::slice::from_raw_parts(close_ptr, close_len)).unwrap_or("")
    };
    eng.wrap_with_pair(o, c).len()
}

/// Multi-step Undo (`⌘Z`).
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_undo(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.undo_action().len()
}

/// Multi-step Redo (`⌘⇧Z`).
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_redo(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.redo_action().len()
}

/// Export calibration TSV for persistent iOS App Group storage.
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_export_calibration_tsv(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.export_calibration_tsv().len()
}

/// Import calibration TSV from persistent iOS App Group storage.
///
/// # Safety
/// `engine` must be valid and `(utf8_ptr, utf8_len)` must be valid UTF-8.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_import_calibration_tsv(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if utf8_ptr.is_null() || utf8_len == 0 {
        return;
    }
    if let Ok(s) = core::str::from_utf8(core::slice::from_raw_parts(utf8_ptr, utf8_len)) {
        eng.import_calibration_tsv(s);
    }
}

/// Search emoji, math/dev symbols, kaomoji & return clipboard ring as JSON.
///
/// # Safety
/// `engine` must be valid; string pointers must be valid UTF-8 when lengths > 0.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_search_palette(
    engine: *mut CrispEngine,
    query_ptr: *const u8,
    query_len: usize,
    cat_ptr: *const u8,
    cat_len: usize,
    limit: u32,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    let q = if query_ptr.is_null() || query_len == 0 {
        ""
    } else {
        core::str::from_utf8(core::slice::from_raw_parts(query_ptr, query_len)).unwrap_or("")
    };
    let cat = if cat_ptr.is_null() || cat_len == 0 {
        "all"
    } else {
        core::str::from_utf8(core::slice::from_raw_parts(cat_ptr, cat_len)).unwrap_or("all")
    };
    eng.search_palette_json(q, cat, limit as usize).len()
}

/// Insert an emoji, symbol, kaomoji, or clipboard item and record MRU usage.
///
/// # Safety
/// `engine` must be valid; `(utf8_ptr, utf8_len)` must be valid UTF-8.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_insert_palette_item(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    if utf8_ptr.is_null() || utf8_len == 0 {
        return 0;
    }
    let s = core::str::from_utf8(core::slice::from_raw_parts(utf8_ptr, utf8_len)).unwrap_or("");
    eng.insert_palette_item(s).len()
}

/// Push an item onto the ephemeral in-memory clipboard ring (max 8 items).
///
/// # Safety
/// `engine` must be valid; `(utf8_ptr, utf8_len)` must be valid UTF-8.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_push_clipboard(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if utf8_ptr.is_null() || utf8_len == 0 {
        return;
    }
    if let Ok(s) = core::str::from_utf8(core::slice::from_raw_parts(utf8_ptr, utf8_len)) {
        eng.push_clipboard(s);
    }
}

/// Clear ephemeral in-memory clipboard ring.
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_clear_clipboard(engine: *mut CrispEngine) {
    if let Some(eng) = engine.as_mut() {
        eng.clear_clipboard();
    }
}

/// Export 26-key learned thumb calibration offsets as JSON into internal response buffer.
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_export_calibration_json(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.export_calibration_json().len()
}

/// Reset per-thumb hitbox calibration offsets.
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_reset_calibration(engine: *mut CrispEngine) {
    if let Some(eng) = engine.as_mut() {
        eng.reset_calibration();
    }
}

/// Export learned personal language model TSV into internal response buffer.
///
/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_export_user_lm(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.export_personal_lm().len()
}

/// Import learned personal language model TSV.
///
/// # Safety
/// `engine` must be valid and `(utf8_ptr, utf8_len)` must be valid UTF-8.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_import_user_lm(
    engine: *mut CrispEngine,
    utf8_ptr: *const u8,
    utf8_len: usize,
) {
    let Some(eng) = engine.as_mut() else { return };
    if utf8_ptr.is_null() || utf8_len == 0 {
        return;
    }
    let slice = core::slice::from_raw_parts(utf8_ptr, utf8_len);
    if let Ok(s) = core::str::from_utf8(slice) {
        eng.import_personal_lm(s);
    }
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_export_layout_json(engine: *mut CrispEngine) -> usize {
    let Some(eng) = engine.as_mut() else { return 0 };
    eng.export_layout_json().len()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_response_ptr(engine: *const CrispEngine) -> *const u8 {
    let Some(eng) = engine.as_ref() else {
        return core::ptr::null();
    };
    eng.last_json_response.as_ptr()
}

/// # Safety
/// `engine` must be valid.
#[no_mangle]
pub unsafe extern "C" fn crisp_engine_response_len(engine: *const CrispEngine) -> usize {
    let Some(eng) = engine.as_ref() else { return 0 };
    eng.last_json_response.len()
}
