//! Zero-Conflict SHARK2 / Banded-DTW + Corner-Anchor Swipe Gesture Decoder.
//!
//! Decodes a continuous normalized `(x, y)` swipe polyline against 10,300+ words in <400 µs.

use crate::decoder::Candidate;
use crate::layout::{KeyKind, KeyboardLayout};
use crate::lexicon::Lexicon;

const N_RESAMPLE: usize = 24;
const DTW_BAND: usize = 3;

pub struct SwipeDecoder;

impl SwipeDecoder {
    pub fn decode(
        layout: &KeyboardLayout,
        lexicon: &Lexicon,
        raw_points: &[(f32, f32)],
        initial_shifted: bool,
        all_caps: bool,
        prev_word_lower: Option<&str>,
    ) -> Vec<Candidate> {
        if raw_points.len() < 3 {
            return Vec::new();
        }

        // 1. Precompute (cx, cy) lookup table for 'a'..'z'
        let mut key_centers = [(0.5_f32, 0.5_f32); 26];
        let mut found_alpha = [false; 26];
        for k in &layout.keys {
            if let KeyKind::Char(ch) = k.kind {
                if ch.is_ascii_alphabetic() {
                    let idx = (ch.to_ascii_lowercase() as u8 - b'a') as usize;
                    key_centers[idx] = (k.cx, k.cy);
                    found_alpha[idx] = true;
                }
            }
        }
        if !found_alpha[0] {
            // Symbols mode active: cannot swipe alphabetic words
            return Vec::new();
        }

        // 2. Deduplicate micro-jitter & compute total arc length
        let mut clean_pts: Vec<(f32, f32)> = Vec::with_capacity(raw_points.len());
        clean_pts.push(raw_points[0]);
        let mut user_arc_len = 0.0_f32;
        for &pt in &raw_points[1..] {
            let prev = *clean_pts.last().unwrap();
            let seg = ((pt.0 - prev.0).powi(2) + (pt.1 - prev.1).powi(2)).sqrt();
            if seg >= 0.006 {
                user_arc_len += seg;
                clean_pts.push(pt);
            }
        }
        if user_arc_len < 0.14 || clean_pts.len() < 2 {
            return Vec::new();
        }

        // 3. Light 3-tap micro-jitter smoothing (only across dense samples so fast-flick corners stay sharp!)
        let mut smooth_pts = clean_pts.clone();
        if clean_pts.len() >= 4 {
            for i in 1..(clean_pts.len() - 1) {
                let dp = (clean_pts[i].0 - clean_pts[i - 1].0).powi(2) + (clean_pts[i].1 - clean_pts[i - 1].1).powi(2);
                let dn = (clean_pts[i + 1].0 - clean_pts[i].0).powi(2) + (clean_pts[i + 1].1 - clean_pts[i].1).powi(2);
                if dp < 0.0056 && dn < 0.0056 {
                    smooth_pts[i].0 = 0.25 * clean_pts[i - 1].0 + 0.50 * clean_pts[i].0 + 0.25 * clean_pts[i + 1].0;
                    smooth_pts[i].1 = 0.25 * clean_pts[i - 1].1 + 0.50 * clean_pts[i].1 + 0.25 * clean_pts[i + 1].1;
                }
            }
        }

        // 4. Extract sharp inflection corners (turning angle > ~52 deg, cos < 0.62)
        let corners = Self::extract_corners(&smooth_pts);

        // 5. Resample user trajectory into N_RESAMPLE equidistant points
        let user_resampled = Self::resample_polyline(&smooth_pts, N_RESAMPLE);

        // 6. Top-5 start & end letter anchors
        let start_pt = smooth_pts[0];
        let end_pt = *smooth_pts.last().unwrap();
        let start_cands = Self::top_alpha_keys(&key_centers, start_pt, 0.044, 5);
        let end_cands = Self::top_alpha_keys(&key_centers, end_pt, 0.048, 5);

        // 7. Score candidates from 26x26 (start, end) lexicon buckets
        let mut scored: Vec<(u32, f32)> = Vec::with_capacity(160);
        let mut ideal_buf: Vec<(f32, f32)> = Vec::with_capacity(20);

        // Precompute 26x26 pairwise key distances so ideal_arc_len requires 0 sqrts in inner loop
        let mut key_dist = [[0.0_f32; 26]; 26];
        for a in 0..26 {
            for b in 0..26 {
                key_dist[a][b] = ((key_centers[a].0 - key_centers[b].0).powi(2)
                    + (key_centers[a].1 - key_centers[b].1).powi(2))
                .sqrt();
            }
        }

        for &(s_idx, s_lp) in &start_cands {
            for &(e_idx, e_lp) in &end_cands {
                if s_lp + e_lp < -3.4 {
                    continue;
                }
                let bucket = &lexicon.swipe_buckets[s_idx * 26 + e_idx];
                for &wid in bucket {
                    let entry = &lexicon.words[wid as usize];
                    let clen = entry.collapsed_len as usize;
                    if clen + 1 < corners.len() {
                        continue;
                    }

                    // Fast zero-sqrt ideal arc-length check using 26x26 table
                    let bytes = entry.canonical.as_bytes();
                    let mut prev_idx = (bytes[0] - b'a') as usize;
                    let mut ideal_arc_len = 0.0_f32;
                    for &b in &bytes[1..] {
                        let cur_idx = (b - b'a') as usize;
                        if cur_idx != prev_idx {
                            ideal_arc_len += key_dist[prev_idx][cur_idx];
                            prev_idx = cur_idx;
                        }
                    }

                    let len_ratio = (user_arc_len + 0.14) / (ideal_arc_len + 0.14);
                    if !(0.60..=1.68).contains(&len_ratio) {
                        continue;
                    }

                    ideal_buf.clear();
                    let mut prev_b = 0u8;
                    for &b in bytes {
                        if b != prev_b {
                            ideal_buf.push(key_centers[(b - b'a') as usize]);
                            prev_b = b;
                        }
                    }

                    let ideal_resampled = Self::resample_polyline(&ideal_buf, N_RESAMPLE);
                    let dtw_mse = Self::banded_dtw_mse(&user_resampled, &ideal_resampled);

                    // Corner coverage penalty: every sharp user corner must lie near some vertex of W
                    let mut corner_pen = 0.0_f32;
                    for &(cx, cy) in &corners {
                        let mut min_d2 = f32::MAX;
                        for &(vx, vy) in &ideal_buf {
                            let d2 = (cx - vx).powi(2) + (cy - vy).powi(2);
                            if d2 < min_d2 {
                                min_d2 = d2;
                            }
                        }
                        // Beyond ~0.040 radius (inside half-key), apply smooth quadratic penalty
                        if min_d2 > 0.0016 {
                            corner_pen += (min_d2 - 0.0016) * 210.0;
                        }
                    }

                    // Word vertex coverage penalty: interior vertices of W shouldn't be skipped by a neighbor key
                    let mut vertex_pen = 0.0_f32;
                    if ideal_buf.len() >= 3 {
                        for &(vx, vy) in &ideal_buf[1..ideal_buf.len() - 1] {
                            let mut min_d2 = f32::MAX;
                            for &(ux, uy) in &user_resampled {
                                let d2 = (vx - ux).powi(2) + (vy - uy).powi(2);
                                if d2 < min_d2 {
                                    min_d2 = d2;
                                }
                            }
                            if min_d2 > 0.0014 {
                                vertex_pen += (min_d2 - 0.0014) * 185.0;
                            }
                        }
                    }

                    let len_pen = ((user_arc_len - ideal_arc_len).abs() / (ideal_arc_len + 0.22)) * 2.60;
                    let shape_score = -dtw_mse * 340.0 - corner_pen - vertex_pen - len_pen;
                    let endpoint_score = (s_lp + e_lp) * 0.95;
                    let lm_score = entry.log_freq * 0.58
                        + lexicon.bigram_boost(prev_word_lower, &entry.canonical) * 0.95
                        + if entry.is_user_word { 1.4 } else { 0.0 };

                    // Subtle dwell bonus for double-letter words (`hello` vs `helo`, `good` vs `god`)
                    let double_bonus = if entry.has_double_letter && raw_points.len() >= 14 {
                        0.18
                    } else {
                        0.0
                    };

                    let total = shape_score + endpoint_score + lm_score + double_bonus;
                    scored.push((wid, total));
                }
            }
        }

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));

        let mut out: Vec<Candidate> = Vec::with_capacity(3);
        for (wid, sc) in scored {
            let entry = &lexicon.words[wid as usize];
            let formatted = Self::apply_casing(&entry.display, initial_shifted, all_caps);
            if out.iter().any(|c| c.text == formatted) {
                continue;
            }
            out.push(Candidate {
                text: formatted,
                score: sc,
                is_literal: false,
                auto_commit_eligible: true,
            });
            if out.len() >= 3 {
                break;
            }
        }
        out
    }

    fn extract_corners(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let mut corners = Vec::new();
        if pts.len() < 3 {
            return corners;
        }
        // Stride across points separated by at least ~0.042 distance to measure real macro-turns
        let mut anchor_i = 0usize;
        for i in 1..(pts.len() - 1) {
            let p_prev = pts[anchor_i];
            let p_curr = pts[i];
            let d1 = ((p_curr.0 - p_prev.0).powi(2) + (p_curr.1 - p_prev.1).powi(2)).sqrt();
            if d1 < 0.042 {
                continue;
            }
            // Look ahead for next point >= 0.042 away
            let mut next_j = None;
            for (j, &p_cand) in pts.iter().enumerate().skip(i + 1) {
                let _ = j;
                let d2 = ((p_cand.0 - p_curr.0).powi(2) + (p_cand.1 - p_curr.1).powi(2)).sqrt();
                if d2 >= 0.042 {
                    next_j = Some((j, p_cand, d2));
                    break;
                }
            }
            let Some((_, p_next, d2)) = next_j else {
                break;
            };

            let ux = (p_curr.0 - p_prev.0) / d1;
            let uy = (p_curr.1 - p_prev.1) / d1;
            let vx = (p_next.0 - p_curr.0) / d2;
            let vy = (p_next.1 - p_curr.1) / d2;
            let cos_theta = ux * vx + uy * vy;

            if cos_theta < 0.58 {
                // Sharp turn! Avoid clustering duplicate corners right next to each other
                let too_close = corners.last().map_or(false, |&(lx, ly): &(f32, f32)| {
                    (p_curr.0 - lx).powi(2) + (p_curr.1 - ly).powi(2) < 0.0036
                });
                if !too_close {
                    corners.push(p_curr);
                }
            }
            anchor_i = i;
        }
        corners.truncate(10);
        corners
    }

    fn resample_polyline(pts: &[(f32, f32)], n: usize) -> [(f32, f32); N_RESAMPLE] {
        let mut out = [pts[0]; N_RESAMPLE];
        if pts.len() == 1 || n <= 1 {
            return out;
        }
        let mut cum = Vec::with_capacity(pts.len());
        cum.push(0.0_f32);
        let mut total = 0.0_f32;
        for i in 1..pts.len() {
            total += ((pts[i].0 - pts[i - 1].0).powi(2) + (pts[i].1 - pts[i - 1].1).powi(2)).sqrt();
            cum.push(total);
        }
        if total < 1e-5 {
            return out;
        }

        let mut seg_idx = 0usize;
        for k in 0..N_RESAMPLE {
            let target = total * (k as f32) / ((N_RESAMPLE - 1) as f32);
            while seg_idx + 1 < cum.len() - 1 && cum[seg_idx + 1] < target {
                seg_idx += 1;
            }
            let seg_len = (cum[seg_idx + 1] - cum[seg_idx]).max(1e-6);
            let t = ((target - cum[seg_idx]) / seg_len).clamp(0.0, 1.0);
            out[k] = (
                pts[seg_idx].0 + t * (pts[seg_idx + 1].0 - pts[seg_idx].0),
                pts[seg_idx].1 + t * (pts[seg_idx + 1].1 - pts[seg_idx].1),
            );
        }
        out
    }

    fn banded_dtw_mse(a: &[(f32, f32); N_RESAMPLE], b: &[(f32, f32); N_RESAMPLE]) -> f32 {
        let mut dp = [[f32::INFINITY; N_RESAMPLE]; N_RESAMPLE];
        let d0 = (a[0].0 - b[0].0).powi(2) + (a[0].1 - b[0].1).powi(2);
        dp[0][0] = d0;

        for i in 0..N_RESAMPLE {
            let j_min = i.saturating_sub(DTW_BAND);
            let j_max = (i + DTW_BAND).min(N_RESAMPLE - 1);
            for j in j_min..=j_max {
                if i == 0 && j == 0 {
                    continue;
                }
                let cost = (a[i].0 - b[j].0).powi(2) + (a[i].1 - b[j].1).powi(2);
                let mut prev = f32::INFINITY;
                if i > 0 {
                    prev = prev.min(dp[i - 1][j]);
                }
                if j > 0 {
                    prev = prev.min(dp[i][j - 1]);
                }
                if i > 0 && j > 0 {
                    prev = prev.min(dp[i - 1][j - 1]);
                }
                dp[i][j] = cost + prev;
            }
        }
        dp[N_RESAMPLE - 1][N_RESAMPLE - 1] / (N_RESAMPLE as f32)
    }

    fn top_alpha_keys(
        centers: &[(f32, f32); 26],
        pt: (f32, f32),
        sigma: f32,
        k: usize,
    ) -> Vec<(usize, f32)> {
        let inv = 0.5 / (sigma * sigma);
        let mut arr: Vec<(usize, f32)> = (0..26)
            .map(|idx| {
                let c = centers[idx];
                let d2 = (pt.0 - c.0).powi(2) + (pt.1 - c.1).powi(2);
                (idx, -d2 * inv)
            })
            .collect();
        arr.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));
        arr.truncate(k);
        arr
    }

    fn apply_casing(display: &str, initial_shifted: bool, all_caps: bool) -> String {
        if all_caps {
            return display.to_ascii_uppercase();
        }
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
