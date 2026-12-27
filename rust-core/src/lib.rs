pub mod calibration;
pub mod context;
pub mod context_lm;
pub mod corpus_words;
pub mod decoder;
pub mod dict_data;
pub mod emoji_catalog;
pub mod engine;
pub mod ffi;
pub mod layout;
pub mod lexicon;
pub mod personal_lm;
pub mod swipe;

#[cfg(test)]
mod tests {
    use crate::engine::CrispEngine;
    use crate::layout::KeyKind;
    use std::time::Instant;

    struct VirtualProxy {
        before: String,
        after: String,
        engine: CrispEngine,
        clock_ms: u64,
    }

    impl VirtualProxy {
        fn new(number_row: bool) -> Self {
            Self {
                before: String::new(),
                after: String::new(),
                engine: CrispEngine::new(number_row),
                clock_ms: 1_000,
            }
        }

        fn text(&self) -> String {
            format!("{}{}", self.before, self.after)
        }

        fn apply_json_response(&mut self, json: &str) {
            let del = Self::parse_usize_field(json, "\"delete_back\":");
            let ins = Self::parse_string_field(json, "\"insert\":\"");
            let cur_delta = Self::parse_i32_field(json, "\"cursor_delta\":");
            for _ in 0..del {
                self.before.pop();
            }
            self.before.push_str(&ins);
            if cur_delta != 0 {
                let all: Vec<char> = self.before.chars().chain(self.after.chars()).collect();
                let cur_pos = self.before.chars().count() as i32;
                let next_pos = (cur_pos + cur_delta).clamp(0, all.len() as i32) as usize;
                self.before = all[..next_pos].iter().collect();
                self.after = all[next_pos..].iter().collect();
            }
        }

        fn tap_xy(&mut self, x: f32, y: f32, drift: f32, long_press: bool, dt_ms: u64) -> String {
            self.clock_ms += dt_ms;
            let resp = self
                .engine
                .on_tap(x, y, drift, self.clock_ms, long_press)
                .to_string();
            self.apply_json_response(&resp);
            resp
        }

        fn tap_char_offset(&mut self, ch: char, dx: f32, dy: f32) -> String {
            if ch == ' ' {
                let sp = self
                    .engine
                    .layout
                    .keys
                    .iter()
                    .find(|k| k.kind == KeyKind::Space)
                    .unwrap();
                return self.tap_xy(sp.cx + dx, sp.cy + dy, 0.02, false, 90);
            }
            if let Some((cx, cy)) = self.engine.layout.key_center_for_char(ch) {
                return self.tap_xy(cx + dx, cy + dy, 0.02, false, 90);
            }
            for k in &self.engine.layout.keys {
                if k.secondary == Some(ch) {
                    let (kx, ky) = (k.cx, k.cy);
                    return self.tap_xy(kx, ky, 0.01, true, 120);
                }
            }
            let sym_btn = self
                .engine
                .layout
                .keys
                .iter()
                .find(|k| k.kind == KeyKind::SymbolsToggle)
                .unwrap()
                .clone();
            self.tap_xy(sym_btn.cx, sym_btn.cy, 0.0, false, 70);
            let target_k = self
                .engine
                .layout
                .keys
                .iter()
                .find(|k| k.kind == KeyKind::Char(ch))
                .expect("char not on alpha or symbol layer")
                .clone();
            let resp = self.tap_xy(target_k.cx, target_k.cy, 0.0, false, 70);
            self.tap_xy(sym_btn.cx, sym_btn.cy, 0.0, false, 70);
            resp
        }

        fn tap_backspace(&mut self) -> String {
            let bk = self
                .engine
                .layout
                .keys
                .iter()
                .find(|k| k.kind == KeyKind::Backspace)
                .unwrap();
            self.tap_xy(bk.cx, bk.cy, 0.0, false, 90)
        }

        fn tap_shift(&mut self, dt_ms: u64) -> String {
            let sh = self
                .engine
                .layout
                .keys
                .iter()
                .find(|k| k.kind == KeyKind::Shift)
                .unwrap();
            self.tap_xy(sh.cx, sh.cy, 0.0, false, dt_ms)
        }

        fn make_noisy_swipe_path(&self, word: &str, noise_amp: f32) -> Vec<(f32, f32)> {
            let mut anchors = Vec::new();
            for ch in word.chars() {
                if let Some(pt) = self.engine.layout.key_center_for_char(ch) {
                    if anchors.last() != Some(&pt) {
                        anchors.push(pt);
                    }
                }
            }
            let mut path = Vec::new();
            if anchors.is_empty() {
                return path;
            }
            for seg in 0..(anchors.len() - 1) {
                let a = anchors[seg];
                let b = anchors[seg + 1];
                let steps = 6usize;
                for s in 0..steps {
                    let t = (s as f32) / (steps as f32);
                    let jx = ((seg * 7 + s * 3) as f32).sin() * noise_amp;
                    let jy = ((seg * 5 + s * 11) as f32).cos() * noise_amp * 0.8;
                    path.push((a.0 + t * (b.0 - a.0) + jx, a.1 + t * (b.1 - a.1) + jy));
                }
            }
            let last = *anchors.last().unwrap();
            path.push((last.0 + noise_amp * 0.4, last.1 - noise_amp * 0.3));
            path
        }

        fn swipe_word(&mut self, word: &str, noise_amp: f32) -> String {
            self.clock_ms += 280;
            let pts = self.make_noisy_swipe_path(word, noise_amp);
            let resp = self.engine.on_swipe(&pts, self.clock_ms).to_string();
            self.apply_json_response(&resp);
            resp
        }

        fn parse_usize_field(json: &str, key: &str) -> usize {
            let idx = json.find(key).expect("missing usize field") + key.len();
            let rest = &json[idx..];
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            rest[..end].parse().unwrap_or(0)
        }

        fn parse_i32_field(json: &str, key: &str) -> i32 {
            let Some(pos) = json.find(key) else { return 0 };
            let rest = &json[pos + key.len()..];
            let end = rest
                .find(|c: char| !c.is_ascii_digit() && c != '-')
                .unwrap_or(rest.len());
            rest[..end].parse().unwrap_or(0)
        }

        fn parse_string_field(json: &str, key: &str) -> String {
            let idx = json.find(key).expect("missing str field") + key.len();
            let mut chars = json[idx..].chars();
            let mut out = String::new();
            while let Some(c) = chars.next() {
                if c == '"' {
                    break;
                }
                if c == '\\' {
                    if let Some(esc) = chars.next() {
                        match esc {
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            '"' => out.push('"'),
                            '\\' => out.push('\\'),
                            other => out.push(other),
                        }
                    }
                } else {
                    out.push(c);
                }
            }
            out
        }
    }

    #[test]
    fn test_20k_popcnt_succinct_trie_and_loanword_diacritics() {
        let mut vp = VirtualProxy::new(true);
        let count = vp.engine.word_count();
        println!("[LEXICON] Expanded POPCNT Succinct Trie dictionary: {} words", count);
        assert!(count >= 20_000, "Expected >=20,000 words, got {}", count);
        assert_eq!(core::mem::size_of::<crate::lexicon::TrieNode>(), 20);

        for ch in "cafe manana jalapeno ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "café mañana jalapeño ");
    }

    #[test]
    fn test_spatial_fat_finger_gaussian_recovery() {
        let mut vp = VirtualProxy::new(true);
        for ch in "keyboard".chars() {
            vp.tap_char_offset(ch, -0.052, 0.008);
        }
        vp.tap_char_offset(' ', 0.0, 0.0);
        assert_eq!(vp.text(), "keyboard ");
    }

    #[test]
    fn test_transpositions_contractions_and_missed_spaces() {
        let mut vp = VirtualProxy::new(true);
        for ch in "im teh guy inbthe room dont worry ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "I'm the guy in the room don't worry ");
    }

    #[test]
    fn test_one_tap_backspace_undo_autocorrect_and_explicit_learn_remove() {
        let mut vp = VirtualProxy::new(false);
        for ch in "teh ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "the ");
        vp.tap_backspace();
        assert_eq!(vp.text(), "teh ");
        // Undoing should NOT auto-learn "teh": typing it again still autocorrects to "the ".
        for ch in "teh ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "teh the ");
        // Explicitly learning "teh" keeps it literal.
        vp.engine.learn_word("teh");
        for ch in "teh ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "teh the teh ");
        // Removing "teh" restores autocorrect back to "the ".
        vp.engine.remove_word("teh");
        for ch in "teh ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "teh the teh the ");
    }

    #[test]
    fn test_never_rewrites_committed_words_and_preserves_valid_words() {
        let mut vp = VirtualProxy::new(true);
        for ch in "iphone keyboard is making me lose my mind fill hill bill sand font ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "iPhone keyboard is making me lose my mind fill hill bill sand font ");
    }

    #[test]
    fn test_double_space_period_and_long_press_symbols() {
        let mut vp = VirtualProxy::new(true);
        for ch in "crisp".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        let sp = vp
            .engine
            .layout
            .keys
            .iter()
            .find(|k| k.kind == KeyKind::Space)
            .unwrap()
            .clone();
        vp.tap_xy(sp.cx, sp.cy, 0.01, false, 80);
        vp.tap_xy(sp.cx, sp.cy, 0.01, false, 140);
        assert_eq!(vp.text(), "crisp. ");

        let (ax, ay) = vp.engine.layout.key_center_for_char('a').unwrap();
        vp.tap_xy(ax, ay, 0.01, true, 120);
        assert_eq!(vp.text(), "crisp. @");

        // Punctuation after a trailing space deletes the space and attaches to the word
        let mut vp2 = VirtualProxy::new(true);
        for ch in "hello ".chars() {
            vp2.tap_char_offset(ch, 0.0, 0.0);
        }
        vp2.tap_char_offset('.', 0.0, 0.0);
        assert_eq!(vp2.text(), "hello.");
        for ch in " world ".chars() {
            vp2.tap_char_offset(ch, 0.0, 0.0);
        }
        vp2.tap_char_offset('?', 0.0, 0.0);
        assert_eq!(vp2.text(), "hello. world?");
    }

    #[test]
    fn test_research_upgrades_elliptical_dynamic_targets_and_retroactive_beam() {
        // 1. 2-word retroactive contextual beam: `were going ` -> `we're going `, `its fine ` -> `it's fine `,
        //    `your welcome ` -> `you're welcome `, `more then ` -> `more than `
        let mut vp = VirtualProxy::new(false);
        for ch in "were going its fine your welcome more then ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "we're going it's fine you're welcome more than ");

        // Verify toggling retroactive_beam OFF preserves literal `were going `
        let mut vp_off = VirtualProxy::new(false);
        vp_off.engine.set_research_flags(true, true, false);
        for ch in "were going ".chars() {
            vp_off.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp_off.text(), "were going ");

        // 2. Anchored invisible dynamic key-target resizing:
        //    After typing `th`, a tap landing in the exact midpoint gap between `e` and `w`
        //    should resolve live to `e` (not `w`), while a dead-center tap on `w` stays `w`!
        let mut vp_dyn = VirtualProxy::new(false);
        vp_dyn.tap_char_offset('t', 0.0, 0.0);
        vp_dyn.tap_char_offset('h', 0.0, 0.0);
        let (ex, ey) = vp_dyn.engine.layout.key_center_for_char('e').unwrap();
        let (wx, wy) = vp_dyn.engine.layout.key_center_for_char('w').unwrap();
        // Tap slightly closer to `w`'s right edge (outside `w`'s inner anchor core) -> trie favors `e`!
        let mid_x = wx * 0.54 + ex * 0.46;
        let mid_y = (wy + ey) * 0.5;
        vp_dyn.tap_xy(mid_x, mid_y, 0.01, false, 90);
        assert_eq!(vp_dyn.text(), "the");

        // Dead-center anchor tap on `w` after `th` must ALWAYS stay `w` (anchor protection!)
        let mut vp_anch = VirtualProxy::new(false);
        vp_anch.tap_char_offset('t', 0.0, 0.0);
        vp_anch.tap_char_offset('h', 0.0, 0.0);
        vp_anch.tap_xy(wx, wy, 0.0, false, 90);
        assert_eq!(vp_anch.text(), "thw");

        // 3. Posture & elliptical touch model smoke check (fast alternating taps -> TwoThumb)
        let mut vp_ell = VirtualProxy::new(false);
        for ch in "the quick brown fox ".chars() {
            vp_ell.tap_char_offset(ch, 0.012, -0.010);
        }
        assert_eq!(vp_ell.engine.calibrator.current_posture, crate::calibration::HandPosture::TwoThumb);
        assert_eq!(vp_ell.text(), "the quick brown fox ");

        // 4. Regression guard: retroactive beam must NEVER revert an autocorrected word back to an OOV typo
        //    (e.g. `enojis for ` -> `emojis for `) and must NEVER corrupt a 1-tap undone word (`ynab ` + bksp + `sguff ` -> `ynab stuff `).
        let mut vp_reg = VirtualProxy::new(false);
        for ch in "the enojis for ".chars() {
            vp_reg.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp_reg.text(), "the emojis for ");
        for ch in "ynab ".chars() {
            vp_reg.tap_char_offset(ch, 0.0, 0.0);
        }
        vp_reg.tap_backspace();
        for ch in "sguff ".chars() {
            vp_reg.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp_reg.text(), "the emojis for ynab stuff ");
    }

    #[test]
    fn test_micro_swipe_rejection_and_backspace_word_scrub() {
        let mut vp = VirtualProxy::new(true);
        for ch in "hello world fast typing".chars() {
            let (cx, cy) = if ch == ' ' {
                let sp = vp.engine.layout.keys.iter().find(|k| k.kind == KeyKind::Space).unwrap();
                (sp.cx, sp.cy)
            } else {
                vp.engine.layout.key_center_for_char(ch).unwrap()
            };
            vp.tap_xy(cx, cy, 0.14, false, 60);
        }
        assert_eq!(vp.text(), "hello world fast typing");

        let (qx, qy) = vp.engine.layout.key_center_for_char('q').unwrap();
        vp.tap_xy(qx, qy, 0.45, false, 60);
        assert_eq!(vp.text(), "hello world fast typing");

        let scrub_json = vp.engine.on_backspace_scrub(-0.25).to_string();
        vp.apply_json_response(&scrub_json);
        assert_eq!(vp.text(), "hello world ");
    }

    #[test]
    fn test_swipe_gesture_sentence_and_punctuation_attachment() {
        let mut vp = VirtualProxy::new(true);
        vp.swipe_word("hello", 0.014);
        assert_eq!(vp.text(), "hello");
        vp.swipe_word("world", 0.014);
        assert_eq!(vp.text(), "hello world");
        vp.tap_char_offset('!', 0.0, 0.0);
        assert_eq!(vp.text(), "hello world!");

        vp.tap_char_offset(' ', 0.0, 0.0);
        vp.swipe_word("definitely", 0.014);
        vp.swipe_word("working", 0.014);
        assert_eq!(vp.text(), "hello world! definitely working");
    }

    #[test]
    fn test_swipe_one_tap_whole_word_delete() {
        let mut vp = VirtualProxy::new(true);
        vp.swipe_word("iphone", 0.012);
        vp.swipe_word("keyboard", 0.012);
        assert_eq!(vp.text(), "iPhone keyboard");
        vp.tap_backspace();
        assert_eq!(vp.text(), "iPhone");
    }

    #[test]
    fn test_bluesky_handle_and_url_context_guard() {
        let mut vp = VirtualProxy::new(true);
        for ch in "ping @alice.bsky.social ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "ping @alice.bsky.social ");
    }

    #[test]
    fn test_slack_double_colon_live_emoji_kaomoji_and_symbol_search() {
        let mut vp = VirtualProxy::new(true);
        // Slack `::salute ` + Space -> `🫡 ` (no closing colon needed!)
        for ch in "::salute ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "🫡 ");

        // Partial `::sal` + accepting slot 0 -> `🫡 `
        for ch in "::sal".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        let chip_resp = vp.engine.accept_candidate(0).to_string();
        vp.apply_json_response(&chip_resp);
        assert_eq!(vp.text(), "🫡 🫡 ");

        // Mid-word `yo::crab `, kaomoji `::table `, math `::arrow `
        for ch in "yo::crab ::table ::arrow ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "🫡 🫡 yo🦀 (╯°□°)╯︵ ┻━┻ → ");
    }

    #[test]
    fn test_pre_tap_trigram_next_word_prediction_and_personal_lm() {
        let mut vp = VirtualProxy::new(true);
        for ch in "on my ".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        // Without touching a letter, slot 0 predicts "way" from trigram ("on", "my", "way")!
        let chip_resp = vp.engine.accept_candidate(0).to_string();
        vp.apply_json_response(&chip_resp);
        assert_eq!(vp.text(), "on my way ");

        // Teach personal transition "crispkey -> zoom" twice, export & re-import
        for _ in 0..2 {
            for ch in "crispkey zoom ".chars() {
                vp.tap_char_offset(ch, 0.0, 0.0);
            }
        }
        let tsv = vp.engine.export_personal_lm().to_string();
        let mut vp2 = VirtualProxy::new(true);
        vp2.engine.import_personal_lm(&tsv);
        let mut last = String::new();
        for ch in "crispkey ".chars() {
            last = vp2.tap_char_offset(ch, 0.0, 0.0);
        }
        assert!(last.contains("\"zoom\""));
    }

    #[test]
    fn test_per_thumb_ema_hitbox_calibration_and_case_cycling() {
        let mut vp = VirtualProxy::new(true);
        for _ in 0..5 {
            for ch in "hello ".chars() {
                let dx = if ch == ' ' { 0.0 } else { 0.026 };
                vp.tap_char_offset(ch, dx, 0.012);
            }
        }
        let (lx, ly) = vp.engine.calibrator.offset_for_idx((b'l' - b'a') as usize);
        assert!(lx > 0.008 && ly > 0.003);

        // In-place Shift case-cycling on tapped word & swiped word without sticky CapsLock
        let mut vp2 = VirtualProxy::new(true);
        for ch in "hi ".chars() {
            vp2.tap_char_offset(ch, 0.0, 0.0);
        }
        for ch in "api".chars() {
            vp2.tap_char_offset(ch, 0.0, 0.0);
        }
        vp2.tap_shift(400);
        assert_eq!(vp2.text(), "hi Api");
        vp2.tap_shift(400);
        assert_eq!(vp2.text(), "hi API");
        vp2.tap_char_offset(' ', 0.0, 0.0);

        vp2.swipe_word("lmao", 0.005);
        assert_eq!(vp2.text(), "hi API lmao");
        vp2.tap_shift(400);
        assert_eq!(vp2.text(), "hi API Lmao");
        vp2.tap_shift(400);
        assert_eq!(vp2.text(), "hi API LMAO");
    }

    #[test]
    fn test_smart_pair_wrapper_and_multi_step_undo_redo() {
        let mut vp = VirtualProxy::new(true);
        for ch in "rust".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        let w1 = vp.engine.wrap_with_pair("`", "`").to_string();
        vp.apply_json_response(&w1);
        assert_eq!(vp.text(), "`rust`");

        let u1 = vp.engine.undo_action().to_string();
        vp.apply_json_response(&u1);
        assert_eq!(vp.text(), "rust");

        let r1 = vp.engine.redo_action().to_string();
        vp.apply_json_response(&r1);
        assert_eq!(vp.text(), "`rust`");

        vp.tap_char_offset(' ', 0.0, 0.0);
        let w2 = vp.engine.wrap_with_pair("\"", "\"").to_string();
        vp.apply_json_response(&w2);
        for ch in "ok".chars() {
            vp.tap_char_offset(ch, 0.0, 0.0);
        }
        assert_eq!(vp.text(), "`rust` \"ok\"");
    }

    #[test]
    fn fuzz_1_000_000_monte_carlo_ffi_and_gesture_ops() {
        let mut eng = CrispEngine::new(true);
        // Verify pathological NaN / Infinity safety first
        let _ = eng.on_tap(f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0, false);
        let _ = eng.on_backspace_scrub(f32::NEG_INFINITY);
        let _ = eng.on_spacebar_trackpad(f32::NAN);
        let _ = eng.on_swipe(&[(f32::NAN, 0.5), (0.2, f32::INFINITY), (0.4, 0.4)], 10);

        // 1,000,000 deterministic Xorshift64 fuzz operations across taps, scrubs, trackpad, emoji, undo/redo
        let mut seed: u64 = 0xC0FFEE_1234_5678;
        let mut next_u64 = || -> u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        let start = Instant::now();
        for step in 0..1_000_000u64 {
            let r = next_u64();
            match r % 32 {
                0..=23 => {
                    let x = ((r & 0xFFFF) as f32 / 65535.0) * 1.1 - 0.05;
                    let y = (((r >> 16) & 0xFFFF) as f32 / 65535.0) * 1.1 - 0.05;
                    let drift = (((r >> 32) & 0xFF) as f32 / 255.0) * 0.42;
                    let lp = (r & 0x1000_0000_0000) != 0;
                    let _ = eng.on_tap(x, y, drift, step * 45, lp);
                }
                24 => {
                    let _ = eng.accept_candidate((r % 3) as usize);
                }
                25 => {
                    let _ = eng.on_backspace_scrub(-0.08 - ((r & 0xFF) as f32 / 255.0) * 0.4);
                }
                26 => {
                    let _ = eng.on_spacebar_trackpad(((r & 0xFF) as f32 / 128.0) - 1.0);
                }
                27 => {
                    let _ = eng.insert_palette_item("🫡🔥🦀");
                }
                28 => {
                    let _ = eng.wrap_with_pair("`", "`");
                }
                29 => {
                    let _ = eng.undo_action();
                }
                30 => {
                    let _ = eng.redo_action();
                }
                _ => {
                    eng.set_one_handed((r % 3) as u8);
                }
            }
            if step % 50_000 == 0 {
                eng.sync_context("Hey @alice.bsky.social 🫡 café ");
            }
        }
        println!(
            "[FUZZ] Completed 1,000,000 Monte Carlo keyboard/FFI/UTF-8 ops in {:.2}s with 0 panics!",
            start.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn benchmark_v3_memory_tap_and_40_word_swipe_accuracy() {
        let mut vp = VirtualProxy::new(true);
        let approx_kb = vp.engine.lexicon.approx_ram_bytes() / 1024;
        println!(
            "[BENCH] CrispKey v3 POPCNT Succinct Trie ({} words + Swipe Index) RAM: ~{} KB ({:.2}% of iOS 50 MB Jetsam cap)",
            vp.engine.word_count(),
            approx_kb,
            (approx_kb as f64 / 51200.0) * 100.0
        );
        assert!(approx_kb < 5000, "RAM footprint must stay <5 MB");

        let phrase = "the iphone keyboard is making me lose my mind build me a rust speed keyboard ";
        let coords: Vec<(f32, f32)> = phrase
            .chars()
            .map(|ch| {
                if ch == ' ' {
                    let sp = vp.engine.layout.keys.iter().find(|k| k.kind == KeyKind::Space).unwrap();
                    (sp.cx, sp.cy)
                } else {
                    let (cx, cy) = vp.engine.layout.key_center_for_char(ch).unwrap();
                    (cx - 0.022, cy + 0.011)
                }
            })
            .collect();

        let t0 = Instant::now();
        let mut ts = 2000u64;
        for _ in 0..50 {
            for &(x, y) in &coords {
                ts += 55;
                let _ = vp.engine.on_tap(x, y, 0.03, ts, false);
            }
        }
        let tap_us = (t0.elapsed().as_nanos() as f64 / 1000.0) / ((coords.len() * 50) as f64);

        let swipe_suite = [
            "keyboard", "definitely", "tomorrow", "bluesky", "ridiculous",
            "working", "iphone", "problem", "awesome", "together",
            "message", "computer", "morning", "because", "something",
            "different", "through", "question", "actually", "unfortunately",
            "hello", "world", "faster", "losing", "mind",
            "screenshots", "algorithms", "tailscale", "comfortably", "rebuilding",
            "important", "without", "between", "another", "everything",
            "obviously", "seriously", "honestly", "literally", "favorite",
        ];
        let mut top1_hits = 0usize;
        let mut top3_hits = 0usize;
        let swipe_paths: Vec<(&str, Vec<(f32, f32)>)> = swipe_suite
            .iter()
            .map(|&w| (w, vp.make_noisy_swipe_path(w, 0.015)))
            .collect();

        let s0 = Instant::now();
        for &(expected, ref pts) in &swipe_paths {
            let cands = crate::swipe::SwipeDecoder::decode(
                &vp.engine.layout,
                &vp.engine.lexicon,
                pts,
                false,
                false,
                None,
            );
            let low_cands: Vec<String> = cands.iter().map(|c| c.text.to_ascii_lowercase()).collect();
            if low_cands.first().map(|s| s.as_str()) == Some(expected) {
                top1_hits += 1;
            }
            if low_cands.iter().any(|s| s == expected) {
                top3_hits += 1;
            }
        }
        let swipe_us = (s0.elapsed().as_nanos() as f64 / 1000.0) / (swipe_suite.len() as f64);
        println!(
            "[BENCH] Tap: {:.2} µs/tap | Swipe: {:.1} µs/swipe | 40-Word Noisy Swipe Top-1: {}/40 ({:.1}%), Top-3: {}/40 ({:.1}%)",
            tap_us,
            swipe_us,
            top1_hits,
            (top1_hits as f64 / 40.0) * 100.0,
            top3_hits,
            (top3_hits as f64 / 40.0) * 100.0
        );
        assert!(top3_hits >= 37, "Expected >=92.5% Top-3 swipe accuracy across 20k+ lexicon, got {}/40", top3_hits);
    }
}
