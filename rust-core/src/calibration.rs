//! Dynamic Per-Thumb 26-Key Spatial Hitbox Auto-Calibration (`ThumbCalibrator`).
//!
//! Learns each user's systematic per-key `(dx, dy)` thumb landing bias via clamped
//! Exponential Moving Average (EMA, alpha = 0.06, max drift ±0.032 x / ±0.038 y).

use crate::layout::KeyboardLayout;

const EMA_ALPHA: f32 = 0.06;
const MAX_OFFSET_X: f32 = 0.032;
const MAX_OFFSET_Y: f32 = 0.038;
const OUTLIER_GATE_X: f32 = 0.068;
const OUTLIER_GATE_Y: f32 = 0.078;

#[derive(Clone, Debug)]
pub struct ThumbCalibrator {
    pub offsets: [(f32, f32); 26],
    pub counts: [u32; 26],
    pub enabled: bool,
}

impl ThumbCalibrator {
    pub fn new() -> Self {
        Self {
            offsets: [(0.0, 0.0); 26],
            counts: [0; 26],
            enabled: true,
        }
    }

    pub fn reset(&mut self) {
        self.offsets = [(0.0, 0.0); 26];
        self.counts = [0; 26];
    }

    #[inline]
    pub fn offset_for_idx(&self, idx: usize) -> (f32, f32) {
        if !self.enabled || idx >= 26 {
            (0.0, 0.0)
        } else {
            self.offsets[idx]
        }
    }

    /// Update EMA offsets when a known alphabetic word commits cleanly (`taps.len() == canonical_lower.len()`).
    pub fn observe_committed_word(
        &mut self,
        layout: &KeyboardLayout,
        canonical_lower: &str,
        taps: &[(f32, f32)],
    ) {
        if !self.enabled || canonical_lower.len() < 3 || canonical_lower.len() != taps.len() {
            return;
        }
        for (b, &(tx, ty)) in canonical_lower.bytes().zip(taps.iter()) {
            if !b.is_ascii_lowercase() {
                continue;
            }
            let idx = (b - b'a') as usize;
            if let Some((kx, ky)) = layout.key_center_for_char(b as char) {
                let err_x = tx - kx;
                let err_y = ty - ky;
                if err_x.abs() <= OUTLIER_GATE_X && err_y.abs() <= OUTLIER_GATE_Y {
                    let (ox, oy) = self.offsets[idx];
                    let nx = if self.counts[idx] == 0 {
                        err_x * 0.25
                    } else {
                        (1.0 - EMA_ALPHA) * ox + EMA_ALPHA * err_x
                    };
                    let ny = if self.counts[idx] == 0 {
                        err_y * 0.25
                    } else {
                        (1.0 - EMA_ALPHA) * oy + EMA_ALPHA * err_y
                    };
                    self.offsets[idx] = (
                        nx.clamp(-MAX_OFFSET_X, MAX_OFFSET_X),
                        ny.clamp(-MAX_OFFSET_Y, MAX_OFFSET_Y),
                    );
                    self.counts[idx] = self.counts[idx].saturating_add(1);
                }
            }
        }
    }

    pub fn export_json(&self) -> String {
        let mut s = String::with_capacity(1024);
        s.push_str("{\"enabled\":");
        s.push_str(if self.enabled { "true" } else { "false" });
        s.push_str(",\"keys\":[");
        for i in 0..26 {
            if i > 0 {
                s.push(',');
            }
            let ch = (b'a' + i as u8) as char;
            let (dx, dy) = self.offsets[i];
            s.push_str(&format!(
                "{{\"ch\":\"{}\",\"dx\":{:.5},\"dy\":{:.5},\"n\":{}}}",
                ch, dx, dy, self.counts[i]
            ));
        }
        s.push_str("]}");
        s
    }

    /// Compact TSV persistence (`ch\tdx\tdy\tcount`).
    pub fn export_tsv(&self) -> String {
        let mut s = String::with_capacity(512);
        for i in 0..26 {
            if self.counts[i] > 0 {
                let ch = (b'a' + i as u8) as char;
                let (dx, dy) = self.offsets[i];
                s.push_str(&format!("{}\t{:.5}\t{:.5}\t{}\n", ch, dx, dy, self.counts[i]));
            }
        }
        s
    }

    pub fn import_tsv(&mut self, tsv: &str) {
        for line in tsv.lines() {
            let mut p = line.split('\t');
            let (Some(ch_s), Some(dx_s), Some(dy_s), Some(n_s)) =
                (p.next(), p.next(), p.next(), p.next())
            else {
                continue;
            };
            let b = ch_s.as_bytes().first().copied().unwrap_or(0);
            if b.is_ascii_lowercase() {
                if let (Ok(dx), Ok(dy), Ok(n)) = (dx_s.parse::<f32>(), dy_s.parse::<f32>(), n_s.parse::<u32>()) {
                    let idx = (b - b'a') as usize;
                    self.offsets[idx] = (
                        dx.clamp(-MAX_OFFSET_X, MAX_OFFSET_X),
                        dy.clamp(-MAX_OFFSET_Y, MAX_OFFSET_Y),
                    );
                    self.counts[idx] = n;
                }
            }
        }
    }
}
