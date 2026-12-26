#ifndef CRISPKEY_H
#define CRISPKEY_H

#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct CrispEngine CrispEngine;

CrispEngine* crisp_engine_new(bool show_number_row);
void crisp_engine_free(CrispEngine* engine);
size_t crisp_engine_word_count(const CrispEngine* engine);

void crisp_engine_set_number_row(CrispEngine* engine, bool enabled);
void crisp_engine_set_autocorrect(CrispEngine* engine, bool enabled);
void crisp_engine_set_swipe_enabled(CrispEngine* engine, bool enabled);
void crisp_engine_set_research_flags(
    CrispEngine* engine,
    bool elliptical,
    bool dynamic_targets,
    bool retroactive_beam
);
void crisp_engine_set_one_handed(CrispEngine* engine, uint8_t mode);

void crisp_engine_add_snippet(
    CrispEngine* engine,
    const uint8_t* trig_ptr,
    size_t trig_len,
    const uint8_t* exp_ptr,
    size_t exp_len
);

void crisp_engine_sync_context(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
void crisp_engine_learn_word(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
void crisp_engine_remove_word(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
size_t crisp_engine_export_dict_words(CrispEngine* engine, uint32_t offset, uint32_t limit);

size_t crisp_engine_on_tap(
    CrispEngine* engine,
    float x_down,
    float y_down,
    float drift_norm,
    uint64_t timestamp_ms,
    bool is_long_press
);

/// Decode a single-finger swipe polyline (`xy_pairs_ptr` holds `2 * point_count` normalized floats).
size_t crisp_engine_on_swipe(
    CrispEngine* engine,
    const float* xy_pairs_ptr,
    size_t point_count,
    uint64_t timestamp_ms
);

size_t crisp_engine_accept_candidate(CrispEngine* engine, uint32_t slot_index);
size_t crisp_engine_cycle_last_word(CrispEngine* engine);
size_t crisp_engine_on_backspace_scrub(CrispEngine* engine, float delta_x_norm);
int32_t crisp_engine_on_spacebar_trackpad(CrispEngine* engine, float delta_x_norm);
size_t crisp_engine_wrap_pair(
    CrispEngine* engine,
    const uint8_t* open_ptr,
    size_t open_len,
    const uint8_t* close_ptr,
    size_t close_len
);
size_t crisp_engine_undo(CrispEngine* engine);
size_t crisp_engine_redo(CrispEngine* engine);
size_t crisp_engine_export_calibration_tsv(CrispEngine* engine);
void crisp_engine_import_calibration_tsv(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
size_t crisp_engine_search_palette(
    CrispEngine* engine,
    const uint8_t* query_ptr,
    size_t query_len,
    const uint8_t* cat_ptr,
    size_t cat_len,
    uint32_t limit
);
size_t crisp_engine_insert_palette_item(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
void crisp_engine_push_clipboard(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
void crisp_engine_clear_clipboard(CrispEngine* engine);
size_t crisp_engine_export_calibration_json(CrispEngine* engine);
void crisp_engine_reset_calibration(CrispEngine* engine);
size_t crisp_engine_export_user_lm(CrispEngine* engine);
void crisp_engine_import_user_lm(CrispEngine* engine, const uint8_t* utf8_ptr, size_t utf8_len);
size_t crisp_engine_export_layout_json(CrispEngine* engine);

const uint8_t* crisp_engine_response_ptr(const CrispEngine* engine);
size_t crisp_engine_response_len(const CrispEngine* engine);

#ifdef __cplusplus
}
#endif

#endif /* CRISPKEY_H */
