//! Viterbi / Beam-Search Spatial + Fuzzy Decoder.
//!
//! Core guarantees:
//! 1. Strictly decodes ONLY the active uncommitted token (never rewrites past words).
//! 2. Combines 2D Gaussian tap likelihood + Zipf word frequency + local bigram boost.
//! 3. Catches adjacent thumb transpositions (`teh` -> `the`) and missed spaces (`inthe` / `inbthe` -> `in the`).
//! 4. Preserves clean literal words and user-learned words without uninvited overrides.

use crate::calibration::ThumbCalibrator;
use crate::emoji_catalog::PaletteManager;
use crate::layout::KeyboardLayout;
use crate::lexicon::{Lexicon, NO_WORD};
use crate::personal_lm::PersonalLM;

const BEAM_WIDTH: usize = 32;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub text: String,
    pub score: f32,
    pub is_literal: bool,
    pub auto_commit_eligible: bool,
}

#[derive(Clone, Copy)]
struct BeamState {
    node_idx: usize,
    spatial_log_p: f32,
}

pub struct Decoder;

impl Decoder {
    pub fn decode(
        layout: &KeyboardLayout,
        lexicon: &Lexicon,
        palette: &PaletteManager,
        personal_lm: &PersonalLM,
        calibrator: Option<&ThumbCalibrator>,
        taps: &[(f32, f32)],
        raw_typed: &str,
        initial_shifted: bool,
        all_caps: bool,
        prev_word_lower: Option<&str>,
    ) -> Vec<Candidate> {
        if raw_typed.is_empty() {
            return Vec::new();
        }

        let raw_lower: String = raw_typed.chars().map(|c| c.to_ascii_lowercase()).collect();
        let is_pure_alpha = raw_typed.chars().all(|c| c.is_ascii_alphabetic()) && taps.len() == raw_typed.len();

        // 0. User Snippet exact trigger check (e.g. `omw` -> `On my way!`)
        if let Some(expansion) = lexicon.lookup_snippet(&raw_lower) {
            return vec![
                Candidate {
                    text: expansion.to_string(),
                    score: 25.0,
                    is_literal: false,
                    auto_commit_eligible: true,
                },
                Candidate {
                    text: raw_typed.to_string(),
                    score: 10.0,
                    is_literal: true,
                    auto_commit_eligible: false,
                },
            ];
        }

        // 0b. Slack-style `::query` Live Inline Emoji / Symbol / Kaomoji Search (e.g. `::salute` -> `🫡` on Space or chip tap!)
        if let Some(slack_q) = raw_typed.strip_prefix("::") {
            let clean_q = slack_q.trim_matches(':').to_ascii_lowercase();
            let mut results: Vec<Candidate> = Vec::with_capacity(3);
            if clean_q.is_empty() {
                // Just typed `::` -> preview popular / recent emojis immediately!
                for g in palette.search("", "all", 3) {
                    results.push(Candidate {
                        text: g.to_string(),
                        score: 15.0,
                        is_literal: false,
                        auto_commit_eligible: false,
                    });
                }
            } else {
                // Search full 150+ catalog + exact shortcode table
                if let Some(exact_emo) = lexicon.lookup_emoji_shortcode(&clean_q) {
                    results.push(Candidate {
                        text: exact_emo.to_string(),
                        score: 120.0,
                        is_literal: false,
                        auto_commit_eligible: true,
                    });
                }
                for g in palette.search(&clean_q, "all", 4) {
                    if !results.iter().any(|c| c.text == g) {
                        let is_first = results.is_empty();
                        results.push(Candidate {
                            text: g.to_string(),
                            score: if is_first { 100.0 } else { 80.0 },
                            is_literal: false,
                            auto_commit_eligible: is_first,
                        });
                    }
                    if results.len() >= 2 {
                        break;
                    }
                }
                results.push(Candidate {
                    text: raw_typed.to_string(),
                    score: 5.0,
                    is_literal: true,
                    auto_commit_eligible: false,
                });
            }
            return results;
        }

        // If token starts with single `:` (emoji shortcode prefix like `:fir`), offer matching `:shortcode:` completions!
        if let Some(short_prefix) = raw_typed.strip_prefix(':') {
            if !short_prefix.is_empty() {
                let low = short_prefix.to_ascii_lowercase();
                let mut matches = Vec::new();
                for &(code, emo) in crate::dict_data::EMOJI_SHORTCODES {
                    if code.starts_with(&low) {
                        matches.push(Candidate {
                            text: emo.to_string(),
                            score: 20.0 - (code.len() as f32 * 0.1),
                            is_literal: false,
                            auto_commit_eligible: code == low,
                        });
                        if matches.len() >= 2 {
                            break;
                        }
                    }
                }
                matches.push(Candidate {
                    text: raw_typed.to_string(),
                    score: 5.0,
                    is_literal: true,
                    auto_commit_eligible: false,
                });
                return matches;
            }
        }

        // If token contains digits/symbols (URLs, handles, numbers), never meddle with it.
        if !is_pure_alpha {
            return vec![Candidate {
                text: raw_typed.to_string(),
                score: 10.0,
                is_literal: true,
                auto_commit_eligible: false,
            }];
        }

        let mut scored: Vec<(String, f32, bool)> = Vec::with_capacity(16);

        // Compute spatial likelihood of the exact literal letters tapped
        let mut literal_spatial = 0.0_f32;
        for (i, &(tx, ty)) in taps.iter().enumerate() {
            let target_ch = raw_lower.as_bytes()[i] as char;
            let prev_tap = if i > 0 { Some(taps[i - 1]) } else { None };
            let dist = layout.spatial_alpha_distribution_elliptical(tx, ty, calibrator, prev_tap);
            let lp = dist
                .iter()
                .find(|&&(c, _)| c == target_ch)
                .map(|&(_, p)| p)
                .unwrap_or(-5.0);
            literal_spatial += lp;
        }
        let avg_literal_spatial = literal_spatial / (taps.len() as f32);

        // 1. Check if raw_lower itself is a known word / contraction
        let mut raw_is_known_clean = false;
        if let Some(wid) = lexicon.exact_word_id(&raw_lower) {
            let entry = &lexicon.words[wid as usize];
            let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical)
                + personal_lm.personal_boost(prev_word_lower, &entry.canonical);
            // User-learned words get an unbeatable bonus so we never "correct" them away.
            // Everyday words (top ~8,000, log_freq > -3.10) stay locked when tapped cleanly (so `font` never becomes `don't`);
            // genuinely obscure/archaic words below -3.10 can still yield to a much higher-frequency adjacent neighbor.
            let is_common = entry.log_freq > -3.10;
            let user_bonus = if entry.is_user_word {
                12.0
            } else if is_common {
                0.85
            } else {
                0.35
            };
            let total = literal_spatial + entry.log_freq * 0.65 + boost + user_bonus;
            let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
            scored.push((formatted, total, entry.display != raw_typed));
            if (is_common && avg_literal_spatial > -0.95) || entry.is_user_word {
                raw_is_known_clean = true;
            }
        }

        // 1b. Ambiguous apostrophe contractions (`were` -> `we're`, `its` -> `it's`, `well` -> `we'll`, etc.):
        // Always surface the contraction in the suggestion bar so 1 tap picks it!
        const AMBIG_CONTRACTIONS: &[(&str, &str)] = &[
            ("were", "we're"),
            ("its", "it's"),
            ("well", "we'll"),
            ("hes", "he's"),
            ("shes", "she's"),
            ("hell", "he'll"),
            ("shell", "she'll"),
            ("id", "I'd"),
            ("ill", "I'll"),
            ("cant", "can't"),
            ("wont", "won't"),
        ];
        for &(plain, contr) in AMBIG_CONTRACTIONS {
            if raw_lower == plain {
                let formatted = Self::apply_casing(contr, initial_shifted, all_caps);
                // Place right behind exact word as top-2 suggestion (or auto-commit for `cant`/`wont`)
                let auto_ok = matches!(plain, "cant" | "wont" | "hes" | "shes");
                let sc = literal_spatial + if auto_ok { 2.5 } else { 0.4 };
                Self::upsert_candidate(&mut scored, formatted, sc, auto_ok);
            }
        }

        // 2. Spatial Gaussian Beam Search over flat Trie
        let mut beam: Vec<BeamState> = vec![BeamState {
            node_idx: 0,
            spatial_log_p: 0.0,
        }];
        let mut next_beam: Vec<BeamState> = Vec::with_capacity(BEAM_WIDTH * 5);

        for (step_idx, &(tx, ty)) in taps.iter().enumerate() {
            next_beam.clear();
            let prev_tap = if step_idx > 0 { Some(taps[step_idx - 1]) } else { None };
            let key_probs = layout.spatial_alpha_distribution_elliptical(tx, ty, calibrator, prev_tap);
            for st in &beam {
                for &(ch, lp) in &key_probs {
                    let c_idx = (ch as u8 - b'a') as usize;
                    let child_node = lexicon.child_at(st.node_idx, c_idx);
                    if child_node != 0 {
                        next_beam.push(BeamState {
                            node_idx: child_node,
                            spatial_log_p: st.spatial_log_p + lp,
                        });
                    }
                }
            }
            // Keep top BEAM_WIDTH states ranked by spatial_log_p + optimistic subtree prior
            next_beam.sort_by(|a, b| {
                let sa = a.spatial_log_p + lexicon.nodes[a.node_idx].max_subtree_score * 0.35;
                let sb = b.spatial_log_p + lexicon.nodes[b.node_idx].max_subtree_score * 0.35;
                sb.partial_cmp(&sa).unwrap_or(core::cmp::Ordering::Equal)
            });
            next_beam.truncate(BEAM_WIDTH);
            core::mem::swap(&mut beam, &mut next_beam);
            if beam.is_empty() {
                break;
            }
        }

        for st in &beam {
            let node = &lexicon.nodes[st.node_idx];
            if node.word_id != NO_WORD {
                let entry = &lexicon.words[node.word_id as usize];
                let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical)
                    + personal_lm.personal_boost(prev_word_lower, &entry.canonical);
                let score = st.spatial_log_p + entry.log_freq * 0.65 + boost;
                let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
                Self::upsert_candidate(&mut scored, formatted, score, true);
            }
            // Also offer instant O(1) prefix completion if 1..=5 letters remaining
            if taps.len() >= 2 && node.best_completion_id != NO_WORD && node.best_completion_id != node.word_id {
                let entry = &lexicon.words[node.best_completion_id as usize];
                let extra_len = entry.canonical.len().saturating_sub(taps.len());
                if entry.log_freq.is_finite() && (1..=5).contains(&extra_len) {
                    let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical)
                        + personal_lm.personal_boost(prev_word_lower, &entry.canonical);
                    let comp_score = st.spatial_log_p + entry.log_freq * 0.60 + boost - 1.35 * (extra_len as f32);
                    let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
                    Self::upsert_candidate(&mut scored, formatted, comp_score, false);
                }
            }
        }

        // 3. Adjacent Thumb Transpositions (`teh` -> `the`, `taht` -> `that`, `jsut` -> `just`)
        // & single missing-letter / extra-letter edits
        let raw_is_in_dict = lexicon.exact_word_id(&raw_lower).is_some();
        if (2..=28).contains(&raw_lower.len()) {
            let bytes = raw_lower.as_bytes();
            // Transpositions (only when raw_lower isn't already a valid dictionary word)
            if !raw_is_in_dict {
                for i in 0..(bytes.len() - 1) {
                    if bytes[i] == bytes[i + 1] {
                        continue;
                    }
                    let mut swapped = bytes.to_vec();
                    swapped.swap(i, i + 1);
                    if let Ok(s_str) = core::str::from_utf8(&swapped) {
                        if let Some(wid) = lexicon.exact_word_id(s_str) {
                            let entry = &lexicon.words[wid as usize];
                            let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical);
                            let score = literal_spatial - 0.55 + entry.log_freq * 0.65 + boost;
                            let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
                            Self::upsert_candidate(&mut scored, formatted, score, true);
                        }
                    }
                }
            }

            // Single accidentally doubled/extra character (`thhe` -> `the`, `helllo` -> `hello`)
            // Never delete a letter from an already-valid dictionary word (e.g. `fill` must never become `I'll`!)
            if !raw_is_in_dict && bytes.len() >= 3 {
                for i in 0..bytes.len() {
                    let mut shorter = Vec::with_capacity(bytes.len() - 1);
                    shorter.extend_from_slice(&bytes[..i]);
                    shorter.extend_from_slice(&bytes[i + 1..]);
                    if let Ok(s_str) = core::str::from_utf8(&shorter) {
                        if let Some(wid) = lexicon.exact_word_id(s_str) {
                            let entry = &lexicon.words[wid as usize];
                            let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical)
                                + personal_lm.personal_boost(prev_word_lower, &entry.canonical);
                            let dup_penalty = if i > 0 && bytes[i] == bytes[i - 1] { 0.45 } else { 1.15 };
                            let score = literal_spatial - dup_penalty + entry.log_freq * 0.65 + boost;
                            let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
                            Self::upsert_candidate(&mut scored, formatted, score, true);
                        }
                    }
                }
            }

            // Single missing character (`ether` -> `either`, `shoudnt` -> `shouldn't`, `uite` -> `quite`)
            if !raw_is_known_clean && (3..=18).contains(&bytes.len()) {
                let mut longer = Vec::with_capacity(bytes.len() + 1);
                for pos in 0..=bytes.len() {
                    longer.clear();
                    longer.extend_from_slice(&bytes[..pos]);
                    longer.push(b'a');
                    longer.extend_from_slice(&bytes[pos..]);
                    for cand_b in b'a'..=b'z' {
                        longer[pos] = cand_b;
                        if let Ok(s_str) = core::str::from_utf8(&longer) {
                            if let Some(wid) = lexicon.exact_word_id(s_str) {
                                let entry = &lexicon.words[wid as usize];
                                let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical)
                                    + personal_lm.personal_boost(prev_word_lower, &entry.canonical);
                                // Slightly favor interior missing letters over prepending/appending
                                let pos_pen = if pos == 0 || pos == bytes.len() { 1.35 } else { 0.95 };
                                let score = literal_spatial - pos_pen + entry.log_freq * 0.65 + boost;
                                let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
                                Self::upsert_candidate(&mut scored, formatted, score, true);
                            }
                        }
                    }
                }
            }

            // Single keyboard-adjacent substitution (catches cross-row thumb drops like `wokld` -> `would`, `everythjng` -> `everything`)
            if !raw_is_known_clean && bytes.len() <= 18 {
                let mut alpha_centers = [(0.0_f32, 0.0_f32); 26];
                for k in &layout.keys {
                    if let crate::layout::KeyKind::Char(ch) = k.kind {
                        if ch.is_ascii_alphabetic() {
                            alpha_centers[(ch.to_ascii_lowercase() as u8 - b'a') as usize] = (k.cx, k.cy);
                        }
                    }
                }
                let mut mutated = bytes.to_vec();
                for pos in 0..mutated.len() {
                    let orig_b = mutated[pos];
                    if !orig_b.is_ascii_lowercase() {
                        continue;
                    }
                    let (ox, oy) = alpha_centers[(orig_b - b'a') as usize];
                    for cand_idx in 0..26u8 {
                        let cand_b = b'a' + cand_idx;
                        if cand_b == orig_b {
                            continue;
                        }
                        let (nx, ny) = alpha_centers[cand_idx as usize];
                        let dist = ((ox - nx).powi(2) + (oy - ny).powi(2)).sqrt();
                        // Physically adjacent horizontal, vertical, or diagonal key across rows (<= 0.30 norm dist)
                        if dist <= 0.30 {
                            mutated[pos] = cand_b;
                            if let Ok(s_str) = core::str::from_utf8(&mutated) {
                                if let Some(wid) = lexicon.exact_word_id(s_str) {
                                    let entry = &lexicon.words[wid as usize];
                                    let boost = lexicon.bigram_boost(prev_word_lower, &entry.canonical)
                                        + personal_lm.personal_boost(prev_word_lower, &entry.canonical);
                                    let score = literal_spatial - (0.85 + dist * 3.2) + entry.log_freq * 0.65 + boost;
                                    let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
                                    Self::upsert_candidate(&mut scored, formatted, score, true);
                                }
                            }
                        }
                    }
                    mutated[pos] = orig_b;
                }
            }
        }

        // 4. Missed-Space & Fat-Fingered-Space (`inthe` -> `in the`, `inbthe` / `onvmy` -> `in the` / `on my`)
        if (4..=28).contains(&raw_lower.len()) && !raw_is_known_clean {
            // 4a. Pure missed space: `raw_lower[..k] + " " + raw_lower[k..]`
            for k in 1..(raw_lower.len() - 1) {
                let left = &raw_lower[..k];
                let right = &raw_lower[k..];
                if let (Some(w1), Some(w2)) = (lexicon.exact_word_id(left), lexicon.exact_word_id(right)) {
                    let e1 = &lexicon.words[w1 as usize];
                    let e2 = &lexicon.words[w2 as usize];
                    if e1.log_freq > -2.4 && e2.log_freq > -2.4 {
                        let pair_boost = lexicon.bigram_boost(Some(&e1.canonical), &e2.canonical);
                        let score = literal_spatial - 0.85 + (e1.log_freq + e2.log_freq) * 0.55 + pair_boost;
                        let joined = format!(
                            "{} {}",
                            Self::apply_casing(&e1.display, initial_shifted, all_caps),
                            if all_caps { e2.display.to_ascii_uppercase() } else { e2.display.clone() }
                        );
                        Self::upsert_candidate(&mut scored, joined, score, true);
                    }
                }
            }

            // 4b. Fat-fingered bottom-row letter (`c`, `v`, `b`, `n`, `m`) instead of Spacebar (`inbthe` -> `in the`)
            let bytes = raw_lower.as_bytes();
            for k in 1..(bytes.len() - 1) {
                if matches!(bytes[k], b'c' | b'v' | b'b' | b'n' | b'm') {
                    let left = &raw_lower[..k];
                    let right = &raw_lower[k + 1..];
                    if let (Some(w1), Some(w2)) = (lexicon.exact_word_id(left), lexicon.exact_word_id(right)) {
                        let e1 = &lexicon.words[w1 as usize];
                        let e2 = &lexicon.words[w2 as usize];
                        if e1.log_freq > -2.2 && e2.log_freq > -2.2 {
                            let pair_boost = lexicon.bigram_boost(Some(&e1.canonical), &e2.canonical);
                            let score = literal_spatial - 0.65 + (e1.log_freq + e2.log_freq) * 0.55 + pair_boost;
                            let joined = format!(
                                "{} {}",
                                Self::apply_casing(&e1.display, initial_shifted, all_caps),
                                if all_caps { e2.display.to_ascii_uppercase() } else { e2.display.clone() }
                            );
                            Self::upsert_candidate(&mut scored, joined, score, true);
                        }
                    }
                }
            }
        }

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));

        // Build top-3 suggestion bar output:
        // - If raw_is_known_clean (user cleanly tapped a valid word), keep it #1 and do NOT override it!
        let mut out: Vec<Candidate> = Vec::with_capacity(3);

        if raw_is_known_clean {
            // Find the formatted version of raw_lower (e.g. `dont` -> `don't`, `iphone` -> `iPhone`, or exact)
            if let Some(pos) = scored.iter().position(|(t, _, _)| {
                t.chars()
                    .filter(|c| c.is_ascii_alphabetic())
                    .map(|c| c.to_ascii_lowercase())
                    .eq(raw_lower.chars())
            }) {
                let (txt, sc, auto_ok) = scored.remove(pos);
                let is_lit = txt == raw_typed;
                out.push(Candidate {
                    text: txt,
                    score: sc + 2.0,
                    is_literal: is_lit,
                    auto_commit_eligible: auto_ok && !is_lit,
                });
            }
        }

        let oov_baseline = if raw_is_known_clean {
            literal_spatial
        } else {
            literal_spatial - 6.8
        };

        for (txt, sc, auto_ok) in scored {
            if out.len() >= 3 {
                break;
            }
            if out.iter().any(|c| c.text == txt) {
                continue;
            }
            // Only auto-commit on Space if candidate beats OOV / literal baseline cleanly
            let margin_ok = auto_ok && (sc >= oov_baseline);
            let is_lit = txt == raw_typed;
            out.push(Candidate {
                text: txt,
                score: sc,
                is_literal: is_lit,
                auto_commit_eligible: margin_ok && !is_lit,
            });
        }

        // Always ensure the exact literal string is present in the suggestion bar so 1 tap locks it in
        if !out.iter().any(|c| c.text == raw_typed) {
            let lit = Candidate {
                text: raw_typed.to_string(),
                score: literal_spatial,
                is_literal: true,
                auto_commit_eligible: false,
            };
            if out.is_empty() {
                out.push(lit);
            } else if out.len() == 1 {
                out.push(lit);
            } else {
                // Place literal in slot 1 (second chip) while preserving top correction in slot 0
                out.truncate(2);
                out.insert(1, lit);
            }
        }

        out.truncate(3);

        // Semantic Slot-3 Emoji Hint (e.g., typing "fire" -> slot 3 shows "🔥", "rust" -> "🦀")
        if let Some(top_word) = out.first().map(|c| c.text.to_ascii_lowercase()) {
            if let Some(emoji) = lexicon.lookup_word_emoji_hint(&top_word) {
                if !out.iter().any(|c| c.text == emoji) {
                    let emo_cand = Candidate {
                        text: emoji.to_string(),
                        score: -10.0,
                        is_literal: false,
                        auto_commit_eligible: false,
                    };
                    if out.len() < 3 {
                        out.push(emo_cand);
                    } else {
                        out[2] = emo_cand;
                    }
                }
            }
        }

        out
    }

    fn upsert_candidate(list: &mut Vec<(String, f32, bool)>, text: String, score: f32, auto_ok: bool) {
        if let Some(existing) = list.iter_mut().find(|x| x.0 == text) {
            if score > existing.1 {
                existing.1 = score;
            }
            existing.2 |= auto_ok;
        } else {
            list.push((text, score, auto_ok));
        }
    }

    fn apply_casing(display: &str, initial_shifted: bool, all_caps: bool) -> String {
        if all_caps {
            return display.to_ascii_uppercase();
        }
        // Preserve mixed-case brand/tech nouns like "iPhone", "iOS", "macOS" even at sentence start
        let has_internal_upper = display.chars().skip(1).any(|c| c.is_ascii_uppercase());
        if initial_shifted && !has_internal_upper {
            let mut chars = display.chars();
            if let Some(first) = chars.next() {
                let mut s = String::with_capacity(display.len());
                s.push(first.to_ascii_uppercase());
                s.push_str(chars.as_str());
                return s;
            }
        }
        display.to_string()
    }
}
