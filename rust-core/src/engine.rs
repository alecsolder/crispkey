//! Stateful CrispKey v2.0 Engine: bridges raw multi-thumb taps & continuous glide paths
//! to deterministic UITextDocumentProxy edits.
//!
//! Includes:
//! - Dual-mode 2D Gaussian Tap Beam Search + Banded-DTW Corner-Anchor Swipe Decoding
//! - Smart Post-Swipe Pending-Space State Machine (auto-spaces next word, attaches punctuation cleanly,
//!   1-tap alternate chip replacement, and 1-tap whole-word swipe delete on Backspace)
//! - Bluesky `@handle.bsky.social`, `#hashtag`, URL, Email & camelCase/snake_case Context Guard
//! - Inline `:shortcode:` Emoji Expansion (`:fire:` -> `🔥`) & Custom Text Snippets (`omw` -> `On my way!`)
//! - 1-tap Backspace Undo of Autocorrect + Session Dictionary Learning
//! - One-Handed Left/Right Pro Max Docking, Spacebar Trackpad, and Backspace Word Scrub

use crate::calibration::ThumbCalibrator;
use crate::context::{ContextGuard, TypingContextMode};
use crate::context_lm;
use crate::decoder::{Candidate, Decoder};
use crate::emoji_catalog::PaletteManager;
use crate::layout::{KeyKind, KeyboardLayout, OneHandedMode, ShiftState};
use crate::lexicon::Lexicon;
use crate::personal_lm::PersonalLM;
use crate::swipe::SwipeDecoder;

pub struct ActionResult {
    pub delete_back: usize,
    pub insert: String,
    pub cursor_delta: i32,
    pub trigger_globe: bool,
    pub layout_changed: bool,
}

#[derive(Clone, Debug)]
struct UndoRecord {
    /// To undo an edit that deleted `deleted_text` and inserted `inserted_chars`,
    /// we delete `inserted_chars` and re-insert `deleted_text`!
    deleted_text: String,
    inserted_text: String,
}

/// Tracks a just-committed swipe word so the next action can auto-space, attach punctuation,
/// swap to an alternate candidate chip, or 1-tap delete the whole swiped word.
#[derive(Clone, Debug)]
struct JustSwipedState {
    /// Total UTF-8 char count inserted (including leading auto-space if one was prepended)
    inserted_total_chars: usize,
    /// Char count of the word itself (for alternate chip replacement)
    word_chars: usize,
    had_leading_space: bool,
}

/// Tracks the most recently committed word + its ranked alternatives so tapping the
/// Retry/Cycle button on the left third of the spacebar swaps it in-place through alternatives.
#[derive(Clone, Debug)]
struct LastCommittedWord {
    alternatives: Vec<String>,
    current_idx: usize,
    delim: String,
}

/// Top hypotheses of the immediately preceding committed word for 2-word retroactive beam decoding.
#[derive(Clone, Debug)]
struct PrevWordBeam {
    committed: String,
    delim: char,
    hypotheses: Vec<(String, f32)>,
}

pub struct CrispEngine {
    pub layout: KeyboardLayout,
    pub lexicon: Lexicon,
    pub personal_lm: PersonalLM,
    pub calibrator: ThumbCalibrator,
    pub palette: PaletteManager,
    pub shift: ShiftState,
    pub autocorrect_enabled: bool,
    pub swipe_enabled: bool,
    pub dynamic_targets_enabled: bool,
    pub retroactive_beam_enabled: bool,

    active_raw: String,
    active_taps: Vec<(f32, f32)>,
    active_initial_shift: bool,
    active_all_caps: bool,
    candidates: Vec<Candidate>,
    showing_next_word_preds: bool,

    prev2_word_lower: Option<String>,
    prev_word_lower: Option<String>,
    context_tail: String,

    /// Stores `(original_raw, committed_replacement_with_delim, was_auto_sentence_shift)`
    last_autocorrect_undo: Option<(String, String, bool)>,
    last_committed_word: Option<LastCommittedWord>,
    prev_beam: Option<PrevWordBeam>,
    just_swiped: Option<JustSwipedState>,
    last_space_ms: u64,
    last_shift_ms: u64,
    trackpad_accum: f32,
    undo_stack: Vec<UndoRecord>,
    redo_stack: Vec<UndoRecord>,

    last_debug_note: String,
    pub last_json_response: String,
}

impl CrispEngine {
    pub fn new(show_number_row: bool) -> Self {
        let mut eng = Self {
            layout: KeyboardLayout::new(show_number_row, false),
            lexicon: Lexicon::new(),
            personal_lm: PersonalLM::new(),
            calibrator: ThumbCalibrator::new(),
            palette: PaletteManager::new(),
            shift: ShiftState::Lower,
            autocorrect_enabled: true,
            swipe_enabled: true,
            dynamic_targets_enabled: true,
            retroactive_beam_enabled: true,
            active_raw: String::with_capacity(32),
            active_taps: Vec::with_capacity(32),
            active_initial_shift: true,
            active_all_caps: false,
            candidates: Vec::with_capacity(3),
            showing_next_word_preds: false,
            prev2_word_lower: None,
            prev_word_lower: None,
            context_tail: String::with_capacity(160),
            last_autocorrect_undo: None,
            last_committed_word: None,
            prev_beam: None,
            just_swiped: None,
            last_space_ms: 0,
            last_shift_ms: 0,
            trackpad_accum: 0.0,
            undo_stack: Vec::with_capacity(32),
            redo_stack: Vec::with_capacity(32),
            last_debug_note: String::with_capacity(48),
            last_json_response: String::with_capacity(640),
        };
        eng.populate_next_word_candidates();
        eng
    }

    pub fn search_palette_json(&mut self, query: &str, category: &str, limit: usize) -> &str {
        let items = self.palette.search(query, category, limit);
        let mut s = String::with_capacity(512);
        s.push_str("{\"items\":[");
        for (i, g) in items.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push('"');
            Self::push_json_escaped_str(&mut s, g);
            s.push('"');
        }
        s.push_str("],\"clipboard\":[");
        for (i, c) in self.palette.clipboard.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push('"');
            Self::push_json_escaped_str(&mut s, c);
            s.push('"');
        }
        s.push_str("]}");
        self.last_json_response = s;
        &self.last_json_response
    }

    pub fn insert_palette_item(&mut self, text: &str) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };
        if text.is_empty() {
            return self.write_action_json(res);
        }
        if self.just_swiped.take().is_some() {
            res.insert.push(' ');
            self.context_tail.push(' ');
        }
        self.palette.record_used(text);
        res.insert.push_str(text);
        self.context_tail.push_str(text);
        self.last_autocorrect_undo = None;
        self.populate_next_word_candidates();
        self.write_action_json(res)
    }

    pub fn push_clipboard(&mut self, clip: &str) {
        self.palette.push_clipboard(clip);
    }

    pub fn clear_clipboard(&mut self) {
        self.palette.clear_clipboard();
    }

    pub fn export_calibration_tsv(&mut self) -> &str {
        self.last_json_response = self.calibrator.export_tsv();
        &self.last_json_response
    }

    pub fn import_calibration_tsv(&mut self, tsv: &str) {
        self.calibrator.import_tsv(tsv);
    }

    /// Wrap the currently active word or just-swiped word in `(open_str, close_str)` (e.g. `"..."`, `` `...` ``, `(...)`),
    /// or if no word is active, insert `open_str + close_str` and place cursor inside (`cursor_delta = -close_chars`).
    pub fn wrap_with_pair(&mut self, open_str: &str, close_str: &str) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };
        if open_str.is_empty() && close_str.is_empty() {
            return self.write_action_json(res);
        }

        if !self.active_raw.is_empty() {
            let word = self.active_raw.clone();
            let old_len = word.chars().count();
            for _ in 0..old_len {
                self.context_tail.pop();
            }
            let wrapped = format!("{}{}{}", open_str, word, close_str);
            self.record_history(&word, &wrapped);
            self.context_tail.push_str(&wrapped);
            res.delete_back = old_len;
            res.insert = wrapped;
            self.active_raw.clear();
            self.active_taps.clear();
            self.populate_next_word_candidates();
            return self.write_action_json(res);
        }

        if let Some(sw) = self.just_swiped.take() {
            let tail_chars: Vec<char> = self.context_tail.chars().collect();
            if tail_chars.len() >= sw.word_chars {
                let word: String = tail_chars[tail_chars.len() - sw.word_chars..].iter().collect();
                for _ in 0..sw.word_chars {
                    self.context_tail.pop();
                }
                let wrapped = format!("{}{}{}", open_str, word, close_str);
                self.record_history(&word, &wrapped);
                self.context_tail.push_str(&wrapped);
                res.delete_back = sw.word_chars;
                res.insert = wrapped;
                self.populate_next_word_candidates();
                return self.write_action_json(res);
            }
        }

        // Empty active token: insert paired delimiters and step cursor inside!
        let pair = format!("{}{}", open_str, close_str);
        let back_steps = -(close_str.chars().count() as i32);
        self.record_history("", &pair);
        self.context_tail.push_str(open_str);
        res.insert = pair;
        res.cursor_delta = back_steps;
        self.write_action_json(res)
    }

    /// Multi-step keyboard `⌘Z` Undo!
    pub fn undo_action(&mut self) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };
        let Some(rec) = self.undo_stack.pop() else {
            return self.write_action_json(res);
        };
        let ins_chars = rec.inserted_text.chars().count();
        for _ in 0..ins_chars {
            self.context_tail.pop();
        }
        self.context_tail.push_str(&rec.deleted_text);
        res.delete_back = ins_chars;
        res.insert = rec.deleted_text.clone();
        self.redo_stack.push(rec);
        self.active_raw.clear();
        self.active_taps.clear();
        self.just_swiped = None;
        self.last_autocorrect_undo = None;
        self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
        self.update_auto_shift_from_tail();
        self.populate_next_word_candidates();
        res.layout_changed = true;
        self.write_action_json(res)
    }

    /// Multi-step keyboard `⌘⇧Z` Redo!
    pub fn redo_action(&mut self) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };
        let Some(rec) = self.redo_stack.pop() else {
            return self.write_action_json(res);
        };
        let del_chars = rec.deleted_text.chars().count();
        for _ in 0..del_chars {
            self.context_tail.pop();
        }
        self.context_tail.push_str(&rec.inserted_text);
        res.delete_back = del_chars;
        res.insert = rec.inserted_text.clone();
        self.undo_stack.push(rec);
        self.active_raw.clear();
        self.active_taps.clear();
        self.just_swiped = None;
        self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
        self.update_auto_shift_from_tail();
        self.populate_next_word_candidates();
        res.layout_changed = true;
        self.write_action_json(res)
    }

    fn record_history(&mut self, deleted_text: &str, inserted_text: &str) {
        if deleted_text.is_empty() && inserted_text.is_empty() {
            return;
        }
        self.redo_stack.clear();
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(UndoRecord {
            deleted_text: deleted_text.to_string(),
            inserted_text: inserted_text.to_string(),
        });
    }

    pub fn export_calibration_json(&mut self) -> &str {
        self.last_json_response = self.calibrator.export_json();
        &self.last_json_response
    }

    pub fn reset_calibration(&mut self) {
        self.calibrator.reset();
    }

    fn cycle_word_case(word: &str) -> (String, ShiftState) {
        let has_alpha = word.chars().any(|c| c.is_ascii_alphabetic());
        if !has_alpha {
            return (word.to_string(), ShiftState::Lower);
        }
        let is_all_lower = word
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .all(|c| c.is_ascii_lowercase());
        let is_all_upper = word
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .all(|c| c.is_ascii_uppercase())
            && word.chars().filter(|c| c.is_ascii_alphabetic()).count() > 1;

        if is_all_lower {
            // lower -> Title
            let mut chars = word.chars();
            let mut out = String::with_capacity(word.len());
            if let Some(f) = chars.next() {
                out.push(f.to_ascii_uppercase());
                for c in chars {
                    out.push(c.to_ascii_lowercase());
                }
            }
            (out, ShiftState::ShiftOnce)
        } else if !is_all_upper {
            // Title (or 1-char upper) -> UPPER
            (word.to_ascii_uppercase(), ShiftState::CapsLock)
        } else {
            // UPPER -> lower
            (word.to_ascii_lowercase(), ShiftState::Lower)
        }
    }

    pub fn export_personal_lm(&mut self) -> &str {
        self.last_json_response = self.personal_lm.export_tsv();
        &self.last_json_response
    }

    pub fn import_personal_lm(&mut self, tsv: &str) {
        self.personal_lm.import_tsv(tsv);
        if self.active_raw.is_empty() && self.just_swiped.is_none() {
            self.populate_next_word_candidates();
        }
    }

    pub fn word_count(&self) -> usize {
        self.lexicon.words.len()
    }

    pub fn set_number_row(&mut self, enabled: bool) {
        if self.layout.show_number_row != enabled {
            self.layout.show_number_row = enabled;
            self.layout.rebuild();
        }
    }

    pub fn set_autocorrect(&mut self, enabled: bool) {
        self.autocorrect_enabled = enabled;
    }

    pub fn set_swipe_enabled(&mut self, enabled: bool) {
        self.swipe_enabled = enabled;
    }

    pub fn set_research_flags(&mut self, elliptical: bool, dynamic_targets: bool, retroactive_beam: bool) {
        self.calibrator.elliptical_enabled = elliptical;
        self.dynamic_targets_enabled = dynamic_targets;
        self.retroactive_beam_enabled = retroactive_beam;
    }

    pub fn set_one_handed(&mut self, mode: u8) {
        let m = match mode {
            1 => OneHandedMode::Left,
            2 => OneHandedMode::Right,
            _ => OneHandedMode::Full,
        };
        if self.layout.one_handed != m {
            self.layout.one_handed = m;
            self.layout.rebuild();
        }
    }

    pub fn add_snippet(&mut self, trigger: &str, expansion: &str) {
        self.lexicon.set_snippet(trigger, expansion);
    }

    pub fn learn_word(&mut self, word: &str) {
        let trimmed = word.trim();
        if !trimmed.is_empty() {
            self.lexicon.insert_word(trimmed, trimmed, 1.5, true);
            self.recompute_candidates();
        }
    }

    pub fn remove_word(&mut self, word: &str) {
        let trimmed = word.trim();
        if !trimmed.is_empty() {
            self.lexicon.remove_word(trimmed);
            self.recompute_candidates();
        }
    }

    pub fn export_dict_words_json(&mut self, offset: usize, limit: usize) -> &str {
        let words = self.lexicon.active_words_slice(offset, limit);
        let mut s = String::with_capacity(words.len() * 12 + 4);
        s.push('[');
        for (i, w) in words.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push('"');
            Self::push_json_escaped_str(&mut s, w);
            s.push('"');
        }
        s.push(']');
        self.last_json_response = s;
        &self.last_json_response
    }

    /// Syncs cursor context from iOS `UITextDocumentProxy.documentContextBeforeInput`.
    pub fn sync_context(&mut self, before_cursor: &str) {
        self.active_raw.clear();
        self.active_taps.clear();
        self.candidates.clear();
        self.last_autocorrect_undo = None;
        self.prev_beam = None;
        self.just_swiped = None;
        // Preserve `last_committed_word` if the text before cursor still ends with our current
        // cycled word + delimiter, so `textDidChange` echoes never break repeated `↻` taps!
        if let Some(ref last) = self.last_committed_word {
            let expected_suffix = format!("{}{}", last.alternatives[last.current_idx], last.delim);
            if !before_cursor.ends_with(&expected_suffix) {
                self.last_committed_word = None;
            }
        }
        self.context_tail.clear();

        let tail_start = before_cursor
            .char_indices()
            .rev()
            .nth(119)
            .map(|(idx, _)| idx)
            .unwrap_or(0);
        self.context_tail.push_str(&before_cursor[tail_start..]);
        self.prev2_word_lower = None;
        if self.context_tail.ends_with(|c: char| c.is_ascii_alphabetic()) {
            self.reattach_trailing_word_from_tail();
        } else {
            self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
            self.update_auto_shift_from_tail();
            self.populate_next_word_candidates();
        }
    }

    /// Re-attaches the trailing word at the end of `context_tail` into `active_raw` + `active_taps`
    /// so backspacing or tapping the cursor back onto a word seamlessly resumes autocorrect & suggestions.
    fn reattach_trailing_word_from_tail(&mut self) {
        let tail = self.context_tail.as_str();
        let start = tail
            .char_indices()
            .rev()
            .find(|&(_, c)| !(c.is_ascii_alphabetic() || c == '\''))
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        let reattached = &tail[start..];
        if !reattached.is_empty() && reattached.len() <= 28 && reattached.chars().any(|c| c.is_ascii_alphabetic()) {
            self.active_raw.clear();
            self.active_taps.clear();
            self.active_raw.push_str(reattached);
            self.active_initial_shift = reattached.chars().next().is_some_and(|c| c.is_ascii_uppercase());
            self.active_all_caps = reattached.len() > 1 && reattached.chars().all(|c| c.is_ascii_uppercase());
            for ch in reattached.chars() {
                let lo = ch.to_ascii_lowercase();
                let (cx, cy) = self.layout.keys.iter()
                    .find(|k| matches!(k.kind, KeyKind::Char(c) if c.to_ascii_lowercase() == lo))
                    .map(|k| (k.cx, k.cy))
                    .unwrap_or((0.5, 0.5));
                self.active_taps.push((cx, cy));
            }
            self.prev_word_lower = Self::extract_last_completed_word(&tail[..start]);
            self.recompute_candidates();
        } else {
            self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
        }
    }

    /// Continuous single-finger glide gesture (`points` in normalized `[0.0, 1.0]` coordinates).
    pub fn on_swipe(&mut self, points: &[(f32, f32)], _timestamp_ms: u64) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };

        if !self.swipe_enabled
            || points.len() < 3
            || self.layout.symbols_mode
            || !points.iter().all(|(x, y)| x.is_finite() && y.is_finite())
        {
            return self.write_action_json(res);
        }

        // First flush any partial tapped word before starting a new swipe
        if !self.active_raw.is_empty() {
            self.commit_active_with_delimiter(' ', true, &mut res);
        }

        let needs_leading_space = self.just_swiped.is_some()
            || (!self.context_tail.is_empty()
                && !self.context_tail.ends_with(|c: char| c.is_whitespace() || matches!(c, '(' | '[' | '"' | '\'' | '@' | '#' | '/')));

        let init_shift = self.shift != ShiftState::Lower;
        let all_caps = self.shift == ShiftState::CapsLock;

        let swipe_cands = SwipeDecoder::decode(
            &self.layout,
            &self.lexicon,
            points,
            init_shift,
            all_caps,
            self.prev_word_lower.as_deref(),
        );

        let Some(best) = swipe_cands.first().cloned() else {
            return self.write_action_json(res);
        };

        if needs_leading_space {
            res.insert.push(' ');
            self.context_tail.push(' ');
        }
        let word_chars = best.text.chars().count();
        res.insert.push_str(&best.text);
        self.context_tail.push_str(&best.text);
        self.record_history("", &res.insert);

        if self.shift == ShiftState::ShiftOnce {
            self.shift = ShiftState::Lower;
            res.layout_changed = true;
        }

        let last_alpha: String = best
            .text
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if !last_alpha.is_empty() {
            self.personal_lm.record_transition(self.prev_word_lower.as_deref(), &best.text);
            self.prev2_word_lower = self.prev_word_lower.take();
            self.prev_word_lower = Some(last_alpha);
        }

        self.just_swiped = Some(JustSwipedState {
            inserted_total_chars: word_chars + usize::from(needs_leading_space),
            word_chars,
            had_leading_space: needs_leading_space,
        });
        self.last_autocorrect_undo = None;
        self.showing_next_word_preds = false;
        self.candidates = swipe_cands;

        self.write_action_json(res)
    }

    pub fn on_tap(
        &mut self,
        x_down: f32,
        y_down: f32,
        drift_norm: f32,
        timestamp_ms: u64,
        is_long_press: bool,
    ) -> &str {
        if !x_down.is_finite()
            || !y_down.is_finite()
            || !drift_norm.is_finite()
            || (drift_norm > 0.38 && !is_long_press)
        {
            return self.write_action_json(ActionResult {
                delete_back: 0,
                insert: String::new(),
                cursor_delta: 0,
                trigger_globe: false,
                layout_changed: false,
            });
        }

        let x = x_down.clamp(0.0, 1.0);
        let y = y_down.clamp(0.0, 1.0);
        self.last_debug_note.clear();
        self.calibrator.observe_tap_timing(x, timestamp_ms);

        // Anchored Dynamic Invisible Key-Target Resizing (Gunawardana et al., ACM IUI 2010):
        // Center taps inside the anchor core are untouched; edge/gap taps expand smoothly
        // toward probable next letters in the active trie prefix.
        let use_dynamic = self.dynamic_targets_enabled
            && !self.layout.symbols_mode
            && !is_long_press
            && (self.active_raw.is_empty()
                || (self.active_raw.chars().all(|c| c.is_ascii_alphabetic())
                    && ContextGuard::classify(&self.context_tail, &self.active_raw) == TypingContextMode::NormalProse));
        let geom_key = *self.layout.nearest_key(x, y);
        let key = if use_dynamic {
            let pref_low: String = self.active_raw.chars().map(|c| c.to_ascii_lowercase()).collect();
            let cal_opt = if self.calibrator.enabled { Some(&self.calibrator) } else { None };
            let prev_tap = self.active_taps.last().copied();
            let resolved = self
                .layout
                .resolve_anchored_dynamic_key(x, y, &pref_low, &self.lexicon, cal_opt, prev_tap);
            if resolved.label_lower != geom_key.label_lower {
                self.last_debug_note = format!("DYN:{}→{}", geom_key.label_lower, resolved.label_lower);
            }
            resolved
        } else {
            geom_key
        };

        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };

        if is_long_press {
            if let Some(sec) = key.secondary {
                self.last_autocorrect_undo = None;
                self.handle_character_input(sec, x, y, true, &mut res);
                return self.write_action_json(res);
            }
        }

        match key.kind {
            KeyKind::Char(base_ch) => {
                self.last_autocorrect_undo = None;
                self.handle_character_input(base_ch, x, y, false, &mut res);
            }
            KeyKind::Space => {
                // If right after a swipe, Space simply finalizes the swipe with a trailing space!
                if self.just_swiped.take().is_some() {
                    res.insert.push(' ');
                    self.context_tail.push(' ');
                    self.last_space_ms = timestamp_ms;
                    self.update_auto_shift_from_tail();
                    self.populate_next_word_candidates();
                    return self.write_action_json(res);
                }

                // Double-space shortcut: `word ` + Space (<420ms) => `word. ` + ShiftOnce!
                if self.active_raw.is_empty()
                    && timestamp_ms.saturating_sub(self.last_space_ms) <= 420
                    && self.context_tail.ends_with(' ')
                    && self.context_tail.len() >= 2
                {
                    let before_space = self.context_tail[..self.context_tail.len() - 1]
                        .chars()
                        .last()
                        .unwrap_or(' ');
                    if before_space.is_ascii_alphanumeric() {
                        self.context_tail.pop();
                        self.context_tail.push_str(". ");
                        res.delete_back = 1;
                        res.insert.push_str(". ");
                        self.last_space_ms = 0;
                        self.last_autocorrect_undo = None;
                        self.populate_next_word_candidates();
                        return self.write_action_json(res);
                    }
                }

                self.commit_active_with_delimiter(' ', true, &mut res);
                self.last_space_ms = timestamp_ms;

                if self.layout.symbols_mode {
                    self.layout.symbols_mode = false;
                    self.layout.rebuild();
                    res.layout_changed = true;
                }
                self.update_auto_shift_from_tail();
                self.populate_next_word_candidates();
            }
            KeyKind::Return => {
                self.just_swiped = None;
                self.commit_active_with_delimiter('\n', true, &mut res);
                self.populate_next_word_candidates();
            }
            KeyKind::Backspace => {
                // 1. 1-tap Whole-Word Delete if we JUST swiped a word!
                if let Some(sw) = self.just_swiped.take() {
                    for _ in 0..sw.inserted_total_chars {
                        self.context_tail.pop();
                    }
                    res.delete_back = sw.inserted_total_chars;
                    self.candidates.clear();
                    self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
                    self.update_auto_shift_from_tail();
                    res.layout_changed = true;
                    return self.write_action_json(res);
                }

                // 2. 1-tap Undo if we JUST autocorrected on Space/punctuation!
                if let Some((orig_raw, committed_with_delim, _auto_shifted)) = self.last_autocorrect_undo.take() {
                    let del_chars = committed_with_delim.chars().count();
                    for _ in 0..del_chars {
                        self.context_tail.pop();
                    }
                    let delim = committed_with_delim.chars().last().unwrap_or(' ');
                    res.delete_back = del_chars;
                    res.insert = format!("{}{}", orig_raw, delim);
                    self.context_tail.push_str(&res.insert);
                    self.prev_beam = None;
                    self.prev_word_lower = Some(orig_raw.to_ascii_lowercase());
                    return self.write_action_json(res);
                }

                self.prev_beam = None;

                if !self.active_raw.is_empty() {
                    self.active_raw.pop();
                    self.active_taps.pop();
                    self.context_tail.pop();
                    res.delete_back = 1;
                    self.recompute_candidates();
                } else if !self.context_tail.is_empty() {
                    self.context_tail.pop();
                    res.delete_back = 1;
                    // If backspacing landed us back inside a word (e.g. `shouldnr ` -> `shouldn`),
                    // re-attach that trailing word into `active_raw` so autocorrect & suggestions resume!
                    if self.context_tail.ends_with(|c: char| c.is_ascii_alphabetic() || c == '\'') {
                        self.reattach_trailing_word_from_tail();
                    } else {
                        self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
                    }
                } else {
                    res.delete_back = 1;
                }
                self.update_auto_shift_from_tail();
                res.layout_changed = true;
            }
            KeyKind::Shift => {
                // Power-User In-Place Case Cycling (`lower` -> `Title` -> `UPPER`) on active or just-swiped word!
                if !self.active_raw.is_empty() && self.active_raw.chars().any(|c| c.is_ascii_alphabetic()) {
                    let old_chars = self.active_raw.chars().count();
                    let (cycled, next_shift) = Self::cycle_word_case(&self.active_raw);
                    for _ in 0..old_chars {
                        self.context_tail.pop();
                    }
                    self.context_tail.push_str(&cycled);
                    self.active_raw = cycled.clone();
                    self.active_initial_shift = next_shift != ShiftState::Lower;
                    self.active_all_caps = next_shift == ShiftState::CapsLock;
                    self.shift = ShiftState::Lower;
                    res.delete_back = old_chars;
                    res.insert = cycled;
                    res.layout_changed = true;
                    self.recompute_candidates();
                    return self.write_action_json(res);
                }

                if let Some(ref mut sw) = self.just_swiped {
                    let tail_chars: Vec<char> = self.context_tail.chars().collect();
                    if tail_chars.len() >= sw.word_chars {
                        let cur_word: String = tail_chars[tail_chars.len() - sw.word_chars..].iter().collect();
                        let (cycled, next_shift) = Self::cycle_word_case(&cur_word);
                        for _ in 0..sw.word_chars {
                            self.context_tail.pop();
                        }
                        self.context_tail.push_str(&cycled);
                        let new_len = cycled.chars().count();
                        sw.inserted_total_chars = new_len + usize::from(sw.had_leading_space);
                        sw.word_chars = new_len;
                        res.delete_back = cur_word.chars().count();
                        res.insert = cycled;
                        res.layout_changed = true;
                        for cand in &mut self.candidates {
                            cand.text = match next_shift {
                                ShiftState::Lower => cand.text.to_ascii_lowercase(),
                                ShiftState::CapsLock => cand.text.to_ascii_uppercase(),
                                ShiftState::ShiftOnce => {
                                    let mut chs = cand.text.chars();
                                    let mut s = String::new();
                                    if let Some(f) = chs.next() {
                                        s.push(f.to_ascii_uppercase());
                                        for c in chs {
                                            s.push(c.to_ascii_lowercase());
                                        }
                                    }
                                    s
                                }
                            };
                        }
                        self.last_shift_ms = timestamp_ms;
                        return self.write_action_json(res);
                    }
                }

                let is_double = timestamp_ms.saturating_sub(self.last_shift_ms) <= 350;
                self.shift = match self.shift {
                    ShiftState::Lower => ShiftState::ShiftOnce,
                    ShiftState::ShiftOnce if is_double => ShiftState::CapsLock,
                    ShiftState::ShiftOnce => ShiftState::Lower,
                    ShiftState::CapsLock => ShiftState::Lower,
                };
                self.last_shift_ms = timestamp_ms;
                res.layout_changed = true;
            }
            KeyKind::SymbolsToggle => {
                self.layout.symbols_mode = !self.layout.symbols_mode;
                self.layout.rebuild();
                res.layout_changed = true;
            }
            KeyKind::Globe => {
                res.trigger_globe = true;
            }
        }

        self.write_action_json(res)
    }

    fn handle_character_input(
        &mut self,
        base_ch: char,
        x: f32,
        y: f32,
        from_secondary: bool,
        res: &mut ActionResult,
    ) {
        // Slack-style `::query` & `:shortcode:` Emoji Search handling on `:`!
        if base_ch == ':' {
            // Case 1: Second `:` right after single `:` -> enter `::` Slack live emoji search mode!
            if self.active_raw == ":" {
                self.push_literal_char(':', x, y, res);
                return;
            }
            // Case 2: Closing `:` on `::query:` or `:shortcode:` -> instant in-place emoji replacement!
            if let Some(slack_inner) = self.active_raw.strip_prefix("::") {
                if !slack_inner.is_empty() {
                    let hit = self
                        .lexicon
                        .lookup_emoji_shortcode(slack_inner)
                        .or_else(|| self.palette.search(slack_inner, "all", 1).first().copied())
                        .map(|s| s.to_string());
                    if let Some(emoji) = hit {
                        let old_chars = self.active_raw.chars().count();
                        for _ in 0..old_chars {
                            self.context_tail.pop();
                        }
                        res.delete_back = old_chars;
                        res.insert.push_str(&emoji);
                        self.context_tail.push_str(&emoji);
                        self.palette.record_used(&emoji);
                        self.active_raw.clear();
                        self.active_taps.clear();
                        self.candidates.clear();
                        self.just_swiped = None;
                        return;
                    }
                }
            }
            if let Some(short_inner) = self.active_raw.strip_prefix(':') {
                if !short_inner.is_empty() && !short_inner.starts_with(':') {
                    if let Some(emoji) = self.lexicon.lookup_emoji_shortcode(short_inner) {
                        let old_chars = self.active_raw.chars().count();
                        for _ in 0..old_chars {
                            self.context_tail.pop();
                        }
                        res.delete_back = old_chars;
                        res.insert.push_str(emoji);
                        self.context_tail.push_str(emoji);
                        self.palette.record_used(emoji);
                        self.active_raw.clear();
                        self.active_taps.clear();
                        self.candidates.clear();
                        self.just_swiped = None;
                        return;
                    }
                }
            }
            // Case 3: Starting `:` (or adopting a trailing `:` right before cursor into `::`!)
            if self.active_raw.is_empty() {
                self.just_swiped = None;
                if self.context_tail.ends_with(':') {
                    // User typed `:` after a word or in symbols mode, then typed a second `:` -> start `::` search!
                    self.active_raw.push_str("::");
                    self.active_taps.push((x, y));
                    self.active_taps.push((x, y));
                    self.context_tail.push(':');
                    res.insert.push(':');
                    self.recompute_candidates();
                    return;
                }
                if self.context_tail.is_empty() || self.context_tail.ends_with(|c: char| c.is_whitespace()) {
                    self.push_literal_char(':', x, y, res);
                    return;
                }
            }
        }

        // While inside `::query` Slack emoji search mode, allow `_`, `+`, `-`, digits, and lowercase letters seamlessly!
        if self.active_raw.starts_with("::")
            && (base_ch.is_ascii_alphanumeric() || matches!(base_ch, '_' | '+' | '-'))
        {
            let ch = base_ch.to_ascii_lowercase();
            if self.shift == ShiftState::ShiftOnce {
                self.shift = ShiftState::Lower;
                res.layout_changed = true;
            }
            self.push_literal_char(ch, x, y, res);
            return;
        }

        if base_ch.is_ascii_alphabetic() && !from_secondary {
            // If user starts tap-typing a letter right after swiping a word, auto-insert separating space!
            if self.just_swiped.take().is_some() {
                res.insert.push(' ');
                self.context_tail.push(' ');
                self.update_auto_shift_from_tail();
            }

            let out_ch = match self.shift {
                ShiftState::Lower => base_ch.to_ascii_lowercase(),
                ShiftState::ShiftOnce | ShiftState::CapsLock => base_ch.to_ascii_uppercase(),
            };
            if self.active_raw.is_empty() {
                self.active_initial_shift = self.shift != ShiftState::Lower;
                self.active_all_caps = self.shift == ShiftState::CapsLock;
            } else if self.shift != ShiftState::CapsLock {
                self.active_all_caps = false;
            }

            self.active_raw.push(out_ch);
            self.active_taps.push((x, y));
            self.context_tail.push(out_ch);
            res.insert.push(out_ch);

            if self.shift == ShiftState::ShiftOnce {
                self.shift = ShiftState::Lower;
                res.layout_changed = true;
            }
            self.recompute_candidates();
        } else if base_ch.is_ascii_alphanumeric() || base_ch == '\'' || base_ch == '_' {
            if self.just_swiped.take().is_some() && base_ch != '\'' {
                res.insert.push(' ');
                self.context_tail.push(' ');
            }
            self.push_literal_char(base_ch, x, y, res);
        } else {
            // Punctuation / delimiter (`.`, `,`, `?`, `!`, `@`, `#`, `/`, `-`, etc.)
            // Notice: if `just_swiped` was active, punctuation attaches directly WITHOUT space (`"Hello!"`)!
            if self.just_swiped.take().is_some() {
                res.insert.push(base_ch);
                self.context_tail.push(base_ch);
                self.candidates.clear();
                return;
            }

            // If a word was just committed with a trailing space (e.g. via suggestion chip or spacebar)
            // and the user types attaching punctuation (`.`, `,`, `?`, `!`, `;`), delete the space
            // so the punctuation snugs right up against the word (`"hello "` + `.` -> `"hello."`)!
            if self.active_raw.is_empty()
                && matches!(base_ch, '.' | ',' | '?' | '!' | ';')
                && self.context_tail.ends_with(' ')
                && self.context_tail.len() >= 2
            {
                let before_sp = self.context_tail[..self.context_tail.len() - 1]
                    .chars()
                    .last()
                    .unwrap_or(' ');
                if before_sp.is_ascii_alphanumeric() || matches!(before_sp, '"' | '\'' | ')' | ']') {
                    self.context_tail.pop();
                    self.context_tail.push(base_ch);
                    res.delete_back = 1;
                    res.insert.push(base_ch);
                    self.last_autocorrect_undo = None;
                    self.last_committed_word = None;
                    self.populate_next_word_candidates();
                    return;
                }
            }

            let ctx_mode = ContextGuard::classify(&self.context_tail, &self.active_raw);
            let allow_auto = ctx_mode == TypingContextMode::NormalProse
                && !from_secondary
                && matches!(base_ch, '.' | ',' | '?' | '!' | ';' | ':');
            self.commit_active_with_delimiter(base_ch, allow_auto, res);
        }
    }

    pub fn accept_candidate(&mut self, slot_index: usize) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };

        let Some(chosen) = self.candidates.get(slot_index).cloned() else {
            return self.write_action_json(res);
        };

        // Case A: User tapped an alternate candidate right after a Swipe! Replace the swiped word in-place!
        if let Some(sw) = self.just_swiped.take() {
            for _ in 0..sw.word_chars {
                self.context_tail.pop();
            }
            res.delete_back = sw.word_chars;
            res.insert = format!("{} ", chosen.text);
            self.context_tail.push_str(&res.insert);
            self.prev_word_lower = chosen
                .text
                .split_whitespace()
                .last()
                .map(|w| w.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_lowercase());
            let _ = sw.had_leading_space;
            self.update_auto_shift_from_tail();
            self.populate_next_word_candidates();
            return self.write_action_json(res);
        }

        // Case B: Pre-tap Next-Word Prediction chip tapped (`active_raw` is empty)!
        if self.active_raw.is_empty() && self.showing_next_word_preds {
            let need_sp = !self.context_tail.is_empty() && !self.context_tail.ends_with(|c: char| c.is_whitespace());
            res.insert = if need_sp {
                format!(" {} ", chosen.text)
            } else {
                format!("{} ", chosen.text)
            };
            self.context_tail.push_str(&res.insert);
            self.personal_lm.record_transition(self.prev_word_lower.as_deref(), &chosen.text);
            let next_low = chosen
                .text
                .chars()
                .filter(|c| c.is_ascii_alphabetic())
                .collect::<String>()
                .to_ascii_lowercase();
            if !next_low.is_empty() {
                self.prev2_word_lower = self.prev_word_lower.take();
                self.prev_word_lower = Some(next_low);
            }
            self.update_auto_shift_from_tail();
            self.populate_next_word_candidates();
            return self.write_action_json(res);
        }

        // Case C: User tapped a suggestion chip while tap-typing an active word
        let old_len = self.active_raw.chars().count();
        for _ in 0..old_len {
            self.context_tail.pop();
        }
        res.delete_back = old_len;
        res.insert = format!("{} ", chosen.text);
        self.context_tail.push_str(&res.insert);

        // Do not auto-learn unknown words on tap; users explicitly add words via long-press confirmation.
        self.personal_lm.record_transition(self.prev_word_lower.as_deref(), &chosen.text);

        let next_low = chosen
            .text
            .split_whitespace()
            .last()
            .map(|w| w.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_lowercase())
            .unwrap_or_default();
        if !next_low.is_empty() {
            self.prev2_word_lower = self.prev_word_lower.take();
            self.prev_word_lower = Some(next_low);
        }
        // Save alternatives so tapping `↻` after a chip tap or mid-word `↻` keeps cycling!
        let mut cycle_alts: Vec<String> = Vec::with_capacity(self.candidates.len() + 2);
        cycle_alts.push(chosen.text.clone());
        for c in &self.candidates {
            if !cycle_alts.iter().any(|x| x == &c.text) {
                cycle_alts.push(c.text.clone());
            }
        }
        if !self.active_raw.is_empty() && !cycle_alts.iter().any(|x| x == &self.active_raw) {
            cycle_alts.push(self.active_raw.clone());
        }
        self.last_committed_word = if cycle_alts.len() > 1 {
            Some(LastCommittedWord {
                alternatives: cycle_alts,
                current_idx: 0,
                delim: " ".to_string(),
            })
        } else {
            None
        };

        self.active_raw.clear();
        self.active_taps.clear();
        self.last_autocorrect_undo = None;
        self.update_auto_shift_from_tail();
        self.populate_next_word_candidates();

        self.write_action_json(res)
    }

    pub fn on_backspace_scrub(&mut self, delta_x_norm: f32) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };
        if !delta_x_norm.is_finite() || delta_x_norm >= -0.06 {
            return self.write_action_json(res);
        }
        self.just_swiped = None;

        let words_to_delete = (((-delta_x_norm) / 0.11).floor().max(1.0) as usize).min(32);
        let mut deleted_chars = 0usize;

        if !self.active_raw.is_empty() {
            let n = self.active_raw.chars().count();
            deleted_chars += n;
            for _ in 0..n {
                self.context_tail.pop();
            }
            self.active_raw.clear();
            self.active_taps.clear();
            self.candidates.clear();
        }

        let remaining_words = if deleted_chars > 0 {
            words_to_delete.saturating_sub(1)
        } else {
            words_to_delete
        };

        let tail_snapshot_before = self.context_tail.clone();
        for _ in 0..remaining_words {
            while self.context_tail.ends_with(|c: char| c.is_whitespace()) {
                self.context_tail.pop();
                deleted_chars += 1;
            }
            while let Some(c) = self.context_tail.chars().last() {
                if c.is_whitespace() {
                    break;
                }
                self.context_tail.pop();
                deleted_chars += 1;
            }
        }
        if deleted_chars > 0 && tail_snapshot_before.len() >= self.context_tail.len() {
            let removed = &tail_snapshot_before[self.context_tail.len()..];
            self.record_history(removed, "");
        }

        res.delete_back = deleted_chars.max(1);
        self.last_autocorrect_undo = None;
        self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
        self.update_auto_shift_from_tail();
        self.write_action_json(res)
    }

    pub fn on_spacebar_trackpad(&mut self, delta_x_norm: f32) -> i32 {
        if !delta_x_norm.is_finite() {
            return 0;
        }
        self.trackpad_accum += delta_x_norm.clamp(-1.0, 1.0);
        let step_unit = 0.024_f32;
        let steps = (self.trackpad_accum / step_unit).trunc() as i32;
        if steps != 0 {
            self.trackpad_accum -= (steps as f32) * step_unit;
            self.active_raw.clear();
            self.active_taps.clear();
            self.candidates.clear();
            self.last_autocorrect_undo = None;
            self.just_swiped = None;
        }
        steps
    }

    pub fn export_layout_json(&mut self) -> &str {
        let mut s = String::with_capacity(4200);
        s.push_str("{\"show_number_row\":");
        s.push_str(if self.layout.show_number_row { "true" } else { "false" });
        s.push_str(",\"symbols_mode\":");
        s.push_str(if self.layout.symbols_mode { "true" } else { "false" });
        s.push_str(",\"one_handed\":");
        s.push_str(&(self.layout.one_handed as u8).to_string());
        s.push_str(",\"word_count\":");
        s.push_str(&self.lexicon.words.len().to_string());
        s.push_str(",\"shift\":\"");
        s.push_str(self.shift_name());
        s.push_str("\",\"keys\":[");

        for (i, k) in self.layout.keys.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let kind_str = match k.kind {
                KeyKind::Char(_) => "char",
                KeyKind::Shift => "shift",
                KeyKind::Backspace => "backspace",
                KeyKind::SymbolsToggle => "symbols",
                KeyKind::Globe => "globe",
                KeyKind::Space => "space",
                KeyKind::Return => "return",
            };
            let disp = match self.shift {
                ShiftState::Lower => k.label_lower,
                ShiftState::ShiftOnce | ShiftState::CapsLock => k.label_upper,
            };
            s.push_str("{\"kind\":\"");
            s.push_str(kind_str);
            s.push_str("\",\"label\":\"");
            Self::push_json_escaped_char(&mut s, disp);
            s.push_str("\",\"secondary\":");
            if let Some(sec) = k.secondary {
                s.push('"');
                Self::push_json_escaped_char(&mut s, sec);
                s.push('"');
            } else {
                s.push_str("null");
            }
            s.push_str(&format!(
                ",\"x\":{:.4},\"y\":{:.4},\"w\":{:.4},\"h\":{:.4}}}",
                k.x, k.y, k.w, k.h
            ));
        }
        s.push_str("]}");
        self.last_json_response = s;
        &self.last_json_response
    }

    fn push_literal_char(&mut self, ch: char, x: f32, y: f32, res: &mut ActionResult) {
        self.active_raw.push(ch);
        self.active_taps.push((x, y));
        self.context_tail.push(ch);
        res.insert.push(ch);
        self.recompute_candidates();
    }

    fn commit_active_with_delimiter(&mut self, delim: char, allow_autocorrect: bool, res: &mut ActionResult) {
        if self.active_raw.is_empty() {
            res.insert.push(delim);
            self.context_tail.push(delim);
            self.last_autocorrect_undo = None;
            return;
        }

        let ctx_mode = ContextGuard::classify(&self.context_tail, &self.active_raw);
        let effective_auto = self.autocorrect_enabled
            && allow_autocorrect
            && ctx_mode == TypingContextMode::NormalProse;

        let orig = self.active_raw.clone();
        let mut final_word = orig.clone();
        let mut did_autocorrect = false;

        if effective_auto {
            if let Some(top) = self.candidates.first() {
                if top.auto_commit_eligible && top.text != orig {
                    final_word = top.text.clone();
                    did_autocorrect = true;
                }
            }
            // Context-aware current-word fix (e.g. `more then` -> `more than`)
            if self.retroactive_beam_enabled {
                if let Some(ctx_fixed) = context_lm::contextual_curr_fix(self.prev_word_lower.as_deref(), &final_word) {
                    if ctx_fixed != final_word {
                        self.last_debug_note = format!("CTX:{}→{}", final_word, ctx_fixed);
                        final_word = ctx_fixed;
                        did_autocorrect = true;
                    }
                }
            }
        }

        // 2-Word Retroactive Contextual Beam Decoding (VelociTap-inspired):
        // Check if committing `final_word` unambiguously disambiguates the immediately preceding word!
        let mut retro_prev_replacement: Option<(String, String)> = None;
        if effective_auto && self.retroactive_beam_enabled && delim == ' ' {
            if let Some(ref prev_b) = self.prev_beam {
                let expected_tail = format!("{}{}{}", prev_b.committed, prev_b.delim, orig);
                let tail_matches_on_boundary = prev_b.delim == ' '
                    && self.context_tail.ends_with(&expected_tail)
                    && self
                        .context_tail
                        .len()
                        .checked_sub(expected_tail.len())
                        .is_some_and(|prefix_len| {
                            prefix_len == 0
                                || self.context_tail[..prefix_len]
                                    .chars()
                                    .last()
                                    .is_some_and(|c| c.is_whitespace())
                        });
                if tail_matches_on_boundary {
                    // 1. High-precision confusable rule (e.g. `were going` -> `we're going`, `its fine` -> `it's fine`)
                    if let Some(fixed_prev) = context_lm::retroactive_prev_fix(&prev_b.committed, &final_word) {
                        if fixed_prev != prev_b.committed {
                            retro_prev_replacement = Some((prev_b.committed.clone(), fixed_prev));
                        }
                    } else if prev_b.hypotheses.len() >= 2 {
                        // 2. Joint 2-word beam rescore over previous word's saved dictionary hypotheses.
                        // Strictly requires a genuine contextual boost (bigram/personal-LM/pair bonus)
                        // and NEVER reverts a dictionary word back to an OOV literal typo!
                        let curr_low: String = final_word
                            .chars()
                            .filter(|c| c.is_ascii_alphabetic() || *c == '\'')
                            .map(|c| c.to_ascii_lowercase())
                            .collect();
                        let base_prev_low: String = prev_b
                            .committed
                            .chars()
                            .filter(|c| c.is_ascii_alphabetic() || *c == '\'')
                            .map(|c| c.to_ascii_lowercase())
                            .collect();
                        let base_ctx = self.lexicon.bigram_boost(Some(&base_prev_low), &curr_low)
                            + self.personal_lm.personal_boost(Some(&base_prev_low), &curr_low)
                            + context_lm::beam_pair_bonus(&base_prev_low, &curr_low);
                        let base_h1_score = prev_b
                            .hypotheses
                            .iter()
                            .find(|(t, _)| t == &prev_b.committed)
                            .map(|(_, s)| *s)
                            .unwrap_or(0.0);
                        let base_joint = base_h1_score + base_ctx;

                        let mut best_alt: Option<(String, f32)> = None;
                        for (h1, h1_sc) in &prev_b.hypotheses {
                            if h1 == &prev_b.committed {
                                continue;
                            }
                            let h1_alpha: String = h1
                                .chars()
                                .filter(|c| c.is_ascii_alphabetic())
                                .map(|c| c.to_ascii_lowercase())
                                .collect();
                            if self.lexicon.exact_word_id(&h1_alpha).is_none() {
                                continue;
                            }
                            let h1_low: String = h1
                                .chars()
                                .filter(|c| c.is_ascii_alphabetic() || *c == '\'')
                                .map(|c| c.to_ascii_lowercase())
                                .collect();
                            let alt_ctx = self.lexicon.bigram_boost(Some(&h1_low), &curr_low)
                                + self.personal_lm.personal_boost(Some(&h1_low), &curr_low)
                                + context_lm::beam_pair_bonus(&h1_low, &curr_low);
                            // Require strong positive contextual evidence for (h1, curr) over (committed, curr)
                            if alt_ctx < base_ctx + 1.5 {
                                continue;
                            }
                            let joint = *h1_sc + alt_ctx;
                            if joint >= base_joint + 1.5 {
                                if best_alt.as_ref().is_none_or(|(_, s)| joint > *s) {
                                    best_alt = Some((h1.clone(), joint));
                                }
                            }
                        }
                        if let Some((best_h1, _)) = best_alt {
                            retro_prev_replacement = Some((prev_b.committed.clone(), best_h1));
                        }
                    }
                }
            }
        }

        if let Some((old_prev, new_prev)) = retro_prev_replacement {
            let del_total = old_prev.chars().count() + 1 + orig.chars().count();
            for _ in 0..del_total {
                self.context_tail.pop();
            }
            let old_pair = format!("{} {}", old_prev, orig);
            let committed_pair = format!("{} {}{}", new_prev, final_word, delim);
            self.record_history(&old_pair, &committed_pair);
            res.delete_back = del_total;
            res.insert = committed_pair.clone();
            self.context_tail.push_str(&committed_pair);
            self.last_autocorrect_undo = Some((old_pair, committed_pair, false));
            self.last_debug_note = format!("RETRO:{}→{}", old_prev, new_prev);
        } else if did_autocorrect {
            let orig_chars = orig.chars().count();
            for _ in 0..orig_chars {
                self.context_tail.pop();
            }
            res.delete_back = orig_chars;
            let committed = format!("{}{}", final_word, delim);
            self.record_history(&orig, &committed);
            res.insert = committed.clone();
            self.context_tail.push_str(&committed);
            let auto_shifted = self.active_initial_shift && !self.active_all_caps;
            self.last_autocorrect_undo = Some((orig.clone(), committed, auto_shifted));
            if self.last_debug_note.is_empty() {
                self.last_debug_note = format!("AUTO:{}→{}", orig, final_word);
            }
        } else {
            res.insert.push(delim);
            self.context_tail.push(delim);
            self.last_autocorrect_undo = None;
        }

        // Save only dictionary-backed hypotheses into `prev_beam` so OOV literals never revert valid fixes
        let mut beam_hyps: Vec<(String, f32)> = Vec::with_capacity(4);
        let final_score = self
            .candidates
            .iter()
            .find(|c| c.text == final_word)
            .map(|c| c.score)
            .unwrap_or(0.0);
        beam_hyps.push((final_word.clone(), final_score));
        for c in &self.candidates {
            if beam_hyps.len() >= 3 {
                break;
            }
            if !c.is_literal && !beam_hyps.iter().any(|(t, _)| t == &c.text) {
                beam_hyps.push((c.text.clone(), c.score));
            }
        }
        self.prev_beam = if delim == ' ' && !final_word.contains(' ') {
            Some(PrevWordBeam {
                committed: final_word.clone(),
                delim,
                hypotheses: beam_hyps,
            })
        } else {
            None
        };

        let last_alpha: String = final_word
            .split_whitespace()
            .last()
            .unwrap_or(&final_word)
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if !last_alpha.is_empty() {
            // Feed clean single-word tap coordinates to Per-Thumb Hitbox Calibrator!
            if !final_word.contains(' ') && self.lexicon.exact_word_id(&last_alpha).is_some() {
                self.calibrator
                    .observe_committed_word(&self.layout, &last_alpha, &self.active_taps);
            }
            self.personal_lm.record_transition(self.prev_word_lower.as_deref(), &final_word);
            self.prev2_word_lower = self.prev_word_lower.take();
            self.prev_word_lower = Some(last_alpha);
        }

        // Record alternatives for 1-tap Retry/Cycle button on the left third of the spacebar
        let mut cycle_alts: Vec<String> = Vec::with_capacity(self.candidates.len() + 2);
        cycle_alts.push(final_word.clone());
        for c in &self.candidates {
            if !cycle_alts.iter().any(|x| x == &c.text) {
                cycle_alts.push(c.text.clone());
            }
        }
        if !cycle_alts.iter().any(|x| x == &orig) {
            cycle_alts.push(orig.clone());
        }
        if cycle_alts.len() > 1 {
            self.last_committed_word = Some(LastCommittedWord {
                alternatives: cycle_alts,
                current_idx: 0,
                delim: delim.to_string(),
            });
        } else {
            self.last_committed_word = None;
        }

        self.active_raw.clear();
        self.active_taps.clear();
        self.candidates.clear();
        self.showing_next_word_preds = false;
    }

    /// Cycles the most recently committed word in-place through its ranked candidate alternatives
    /// (`committed -> alt1 -> alt2 -> literal -> ...`). If currently mid-word, accepts the next
    /// candidate instead.
    pub fn cycle_last_word(&mut self) -> &str {
        let mut res = ActionResult {
            delete_back: 0,
            insert: String::new(),
            cursor_delta: 0,
            trigger_globe: false,
            layout_changed: false,
        };

        // If user is mid-word, cycle straight to the first alternative that differs from `active_raw`
        if !self.active_raw.is_empty() {
            if let Some(alt_idx) = self.candidates.iter().position(|c| c.text != self.active_raw) {
                return self.accept_candidate(alt_idx);
            }
            return self.write_action_json(res);
        }

        if let Some(ref mut last) = self.last_committed_word {
            if last.alternatives.len() > 1 {
                let old_word = last.alternatives[last.current_idx].clone();
                let next_idx = (last.current_idx + 1) % last.alternatives.len();
                let new_word = last.alternatives[next_idx].clone();
                let delim = last.delim.clone();
                last.current_idx = next_idx;

                let del_chars = old_word.chars().count() + delim.chars().count();
                for _ in 0..del_chars {
                    self.context_tail.pop();
                }
                let replacement = format!("{}{}", new_word, delim);
                self.context_tail.push_str(&replacement);
                res.delete_back = del_chars;
                res.insert = replacement;
                self.last_autocorrect_undo = None;
                self.just_swiped = None;
                self.prev_word_lower = Self::extract_last_completed_word(&self.context_tail);
                self.update_auto_shift_from_tail();
                self.populate_next_word_candidates();
            }
        }
        self.write_action_json(res)
    }

    fn populate_next_word_candidates(&mut self) {
        if !self.active_raw.is_empty() || self.just_swiped.is_some() {
            return;
        }
        if ContextGuard::classify(&self.context_tail, "") == TypingContextMode::StructuredLiteral
            && !self.context_tail.ends_with(' ')
        {
            self.candidates.clear();
            self.showing_next_word_preds = false;
            return;
        }
        let is_sentence_start = self.shift != ShiftState::Lower && (self.context_tail.is_empty()
            || self.context_tail.trim_end_matches(' ').ends_with(['.', '!', '?', '\n']));
        let preds = self.lexicon.predict_next_words(
            self.prev2_word_lower.as_deref(),
            self.prev_word_lower.as_deref(),
            &self.personal_lm,
            is_sentence_start,
        );
        self.candidates = preds
            .into_iter()
            .map(|t| Candidate {
                text: t,
                score: 1.0,
                is_literal: false,
                auto_commit_eligible: false,
            })
            .collect();
        self.showing_next_word_preds = !self.candidates.is_empty();
    }

    fn recompute_candidates(&mut self) {
        self.showing_next_word_preds = false;
        if self.active_raw.is_empty() {
            self.populate_next_word_candidates();
            return;
        }
        if ContextGuard::classify(&self.context_tail, &self.active_raw) == TypingContextMode::StructuredLiteral {
            self.candidates = vec![Candidate {
                text: self.active_raw.clone(),
                score: 10.0,
                is_literal: true,
                auto_commit_eligible: false,
            }];
            return;
        }
        let cal_opt = if self.calibrator.enabled {
            Some(&self.calibrator)
        } else {
            None
        };
        self.candidates = Decoder::decode(
            &self.layout,
            &self.lexicon,
            &self.palette,
            &self.personal_lm,
            cal_opt,
            &self.active_taps,
            &self.active_raw,
            self.active_initial_shift,
            self.active_all_caps,
            self.prev_word_lower.as_deref(),
        );
    }

    fn update_auto_shift_from_tail(&mut self) {
        if self.shift == ShiftState::CapsLock || !self.active_raw.is_empty() {
            return;
        }
        // Auto-capitalization disabled per user preference; manual Shift/CapsLock still work normally.
        self.shift = ShiftState::Lower;
    }

    fn extract_last_completed_word(tail: &str) -> Option<String> {
        let word = tail
            .split(|c: char| !c.is_ascii_alphabetic() && c != '\'')
            .filter(|s| !s.is_empty())
            .last()?;
        let clean: String = word
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if clean.is_empty() {
            None
        } else {
            Some(clean)
        }
    }

    fn shift_name(&self) -> &'static str {
        match self.shift {
            ShiftState::Lower => "lower",
            ShiftState::ShiftOnce => "shift",
            ShiftState::CapsLock => "caps",
        }
    }

    fn write_action_json(&mut self, res: ActionResult) -> &str {
        let mut s = String::with_capacity(420);
        s.push_str("{\"delete_back\":");
        s.push_str(&res.delete_back.to_string());
        s.push_str(",\"insert\":\"");
        Self::push_json_escaped_str(&mut s, &res.insert);
        s.push_str("\",\"cursor_delta\":");
        s.push_str(&res.cursor_delta.to_string());
        s.push_str(",\"globe\":");
        s.push_str(if res.trigger_globe { "true" } else { "false" });
        s.push_str(",\"layout_changed\":");
        s.push_str(if res.layout_changed { "true" } else { "false" });
        s.push_str(",\"shift\":\"");
        s.push_str(self.shift_name());
        s.push_str("\",\"active_word\":\"");
        Self::push_json_escaped_str(&mut s, &self.active_raw);
        s.push_str("\",\"swiped\":");
        s.push_str(if self.just_swiped.is_some() { "true" } else { "false" });
        s.push_str(",\"auto_index\":");
        let auto_idx = if self.just_swiped.is_some()
            || (self.autocorrect_enabled
                && self.candidates.first().map(|c| c.auto_commit_eligible).unwrap_or(false))
        {
            "0"
        } else {
            "-1"
        };
        s.push_str(auto_idx);
        s.push_str(",\"candidates\":[");
        for (i, c) in self.candidates.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push('"');
            Self::push_json_escaped_str(&mut s, &c.text);
            s.push('"');
        }
        let posture_short = match self.calibrator.current_posture {
            crate::calibration::HandPosture::TwoThumb => "2T",
            crate::calibration::HandPosture::OneThumbRight => "1R",
            crate::calibration::HandPosture::OneThumbLeft => "1L",
        };
        s.push_str("],\"posture\":\"");
        s.push_str(posture_short);
        s.push_str("\",\"debug_note\":\"");
        Self::push_json_escaped_str(&mut s, &self.last_debug_note);
        s.push_str("\"}");
        self.last_json_response = s;
        &self.last_json_response
    }

    fn push_json_escaped_str(out: &mut String, text: &str) {
        for ch in text.chars() {
            Self::push_json_escaped_char(out, ch);
        }
    }

    fn push_json_escaped_char(out: &mut String, ch: char) {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
}
