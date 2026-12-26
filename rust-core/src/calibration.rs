//! Posture- & Travel-Aware Elliptical Touch Model (`ThumbCalibrator`).
//!
//! Implements:
//! 1. Hierarchical Spatial Backoff Model (Yin et al., CHI 2013):
//!    Per-key mean `(dx, dy)` + 2x2 error covariance `(var_x, var_y, cov_xy)` with
//!    online posture classification (`TwoThumb`, `OneThumbRight`, `OneThumbLeft`)
//!    and smooth shrinkage backoff (`w = n / (n + K)`) to the posture-level prior.
//! 2. Rotational Dual Gaussian Travel Elongation (Bi & Zhai, CHI 2013):
//!    Elongates the 2x2 touch covariance ellipse along the incoming thumb travel vector
//!    `u = (dx_t, dy_t) / ||d||` so fast inter-key overshoots/undershoots score accurately.

use crate::layout::KeyboardLayout;

const EMA_ALPHA: f32 = 0.08;
const COV_ALPHA: f32 = 0.07;
const POSTURE_ALPHA: f32 = 0.14;
const MAX_OFFSET_X: f32 = 0.034;
const MAX_OFFSET_Y: f32 = 0.040;
const OUTLIER_GATE_X: f32 = 0.072;
const OUTLIER_GATE_Y: f32 = 0.084;
const BACKOFF_K: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandPosture {
    TwoThumb = 0,
    OneThumbRight = 1,
    OneThumbLeft = 2,
}

impl HandPosture {
    #[inline]
    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            HandPosture::TwoThumb => "two_thumb",
            HandPosture::OneThumbRight => "one_thumb_right",
            HandPosture::OneThumbLeft => "one_thumb_left",
        }
    }
}

/// Full 2x2 bivariate Gaussian parameters for a single key or posture prior.
#[derive(Clone, Copy, Debug)]
pub struct Gaussian2D {
    pub dx: f32,
    pub dy: f32,
    pub var_x: f32,
    pub var_y: f32,
    pub cov_xy: f32,
    pub count: u32,
}

impl Gaussian2D {
    pub fn default_with_sigmas(sx: f32, sy: f32) -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            var_x: sx * sx,
            var_y: sy * sy,
            cov_xy: 0.0,
            count: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ThumbCalibrator {
    /// Legacy per-key offsets kept in sync for backward-compatible TSV/JSON export.
    pub offsets: [(f32, f32); 26],
    pub counts: [u32; 26],
    /// Per-posture hierarchical backoff models: `[posture][key_idx]`
    pub key_models: [[Gaussian2D; 26]; 3],
    /// Posture-level global priors: `[posture]`
    pub posture_priors: [Gaussian2D; 3],
    pub current_posture: HandPosture,
    /// Smoothed posture scores `[TwoThumb, OneThumbRight, OneThumbLeft]`
    posture_scores: [f32; 3],
    last_tap_x: Option<f32>,
    last_tap_ms: u64,
    pub enabled: bool,
    pub elliptical_enabled: bool,
}

impl ThumbCalibrator {
    pub fn new() -> Self {
        let base = Gaussian2D::default_with_sigmas(0.056, 0.072);
        Self {
            offsets: [(0.0, 0.0); 26],
            counts: [0; 26],
            key_models: [[base; 26]; 3],
            posture_priors: [base; 3],
            current_posture: HandPosture::TwoThumb,
            posture_scores: [0.65, 0.25, 0.10],
            last_tap_x: None,
            last_tap_ms: 0,
            enabled: true,
            elliptical_enabled: true,
        }
    }

    pub fn reset(&mut self) {
        let base = Gaussian2D::default_with_sigmas(0.056, 0.072);
        self.offsets = [(0.0, 0.0); 26];
        self.counts = [0; 26];
        self.key_models = [[base; 26]; 3];
        self.posture_priors = [base; 3];
        self.current_posture = HandPosture::TwoThumb;
        self.posture_scores = [0.65, 0.25, 0.10];
        self.last_tap_x = None;
        self.last_tap_ms = 0;
    }

    /// Online posture classifier (Yin et al., CHI 2013):
    /// Fast alternating left/right taps (< 240ms across wide span > 0.34) strongly indicate TwoThumb;
    /// slower wide-span travel (> 260ms) or asymmetric right/left drift indicates single-thumb grip.
    pub fn observe_tap_timing(&mut self, x: f32, timestamp_ms: u64) {
        if let Some(prev_x) = self.last_tap_x {
            let dt = timestamp_ms.saturating_sub(self.last_tap_ms);
            let span = (x - prev_x).abs();
            if dt > 25 && dt < 900 && span > 0.22 {
                let mut evidence = [0.33_f32; 3];
                let crosses_mid = (prev_x < 0.46 && x > 0.54) || (prev_x > 0.54 && x < 0.46);
                if crosses_mid && dt <= 235 {
                    // Rapid hand alternation across the center line = classic two-thumb typing
                    evidence = [0.86, 0.09, 0.05];
                } else if crosses_mid && dt >= 290 {
                    // Noticeable travel flight time across keyboard = single thumb reaching
                    if x > 0.55 {
                        evidence = [0.20, 0.60, 0.20];
                    } else {
                        evidence = [0.20, 0.25, 0.55];
                    }
                } else {
                    evidence = [0.50, 0.30, 0.20];
                }
                for i in 0..3 {
                    self.posture_scores[i] =
                        (1.0 - POSTURE_ALPHA) * self.posture_scores[i] + POSTURE_ALPHA * evidence[i];
                }
                if self.posture_scores[0] >= self.posture_scores[1]
                    && self.posture_scores[0] >= self.posture_scores[2]
                {
                    self.current_posture = HandPosture::TwoThumb;
                } else if self.posture_scores[1] >= self.posture_scores[2] {
                    self.current_posture = HandPosture::OneThumbRight;
                } else {
                    self.current_posture = HandPosture::OneThumbLeft;
                }
            }
        }
        self.last_tap_x = Some(x);
        self.last_tap_ms = timestamp_ms;
    }

    #[inline]
    pub fn offset_for_idx(&self, idx: usize) -> (f32, f32) {
        if !self.enabled || idx >= 26 {
            (0.0, 0.0)
        } else {
            self.offsets[idx]
        }
    }

    /// Computes Hierarchical Spatial Backoff 2D Gaussian log-probability for tap `(x, y)`
    /// against key `idx` at center `(kx, ky)`, optionally elongated along incoming thumb travel
    /// from `prev_tap` (Rotational Dual Gaussian).
    #[inline]
    pub fn elliptical_log_prob(
        &self,
        idx: usize,
        x: f32,
        y: f32,
        kx: f32,
        ky: f32,
        base_sx: f32,
        base_sy: f32,
        prev_tap: Option<(f32, f32)>,
    ) -> f32 {
        let base_vx = base_sx * base_sx;
        let base_vy = base_sy * base_sy;

        if !self.enabled || idx >= 26 {
            let dx = x - kx;
            let dy = y - ky;
            return -0.5 * (dx * dx / base_vx + dy * dy / base_vy);
        }

        if !self.elliptical_enabled {
            let (ox, oy) = self.offsets[idx];
            let dx = x - (kx + ox);
            let dy = y - (ky + oy);
            return -0.5 * (dx * dx / base_vx + dy * dy / base_vy);
        }

        let p = self.current_posture.idx();
        let km = self.key_models[p][idx];
        let pm = self.posture_priors[p];

        // Hierarchical shrinkage weight: rare keys gracefully back off to posture prior + base sigma
        let w_key = (km.count as f32) / (km.count as f32 + BACKOFF_K);
        let w_post = (pm.count as f32) / (pm.count as f32 + 12.0);

        let prior_dx = w_post * pm.dx;
        let prior_dy = w_post * pm.dy;
        let prior_vx = w_post * pm.var_x + (1.0 - w_post) * base_vx;
        let prior_vy = w_post * pm.var_y + (1.0 - w_post) * base_vy;
        let prior_cxy = w_post * pm.cov_xy;

        let mut mu_x = kx + (w_key * km.dx + (1.0 - w_key) * prior_dx).clamp(-MAX_OFFSET_X, MAX_OFFSET_X);
        let mut mu_y = ky + (w_key * km.dy + (1.0 - w_key) * prior_dy).clamp(-MAX_OFFSET_Y, MAX_OFFSET_Y);

        let mut vx = (w_key * km.var_x + (1.0 - w_key) * prior_vx).clamp(base_vx * 0.55, base_vx * 2.1);
        let mut vy = (w_key * km.var_y + (1.0 - w_key) * prior_vy).clamp(base_vy * 0.55, base_vy * 2.1);
        let max_cov = (vx * vy).sqrt() * 0.55;
        let mut cxy = (w_key * km.cov_xy + (1.0 - w_key) * prior_cxy).clamp(-max_cov, max_cov);

        // Rotational Dual Gaussian elongation along incoming thumb travel vector
        if let Some((px, py)) = prev_tap {
            let tx = kx - px;
            let ty = ky - py;
            let dist = (tx * tx + ty * ty).sqrt();
            if dist > 0.05 && dist < 0.55 {
                let ux = tx / dist;
                let uy = ty / dist;
                let elong = base_vx * 0.28 * (dist / 0.25).min(1.2);
                vx += elong * ux * ux;
                vy += elong * uy * uy;
                cxy += elong * ux * uy;
                // Slight momentum shift in travel direction (~0.5% screen width)
                mu_x += ux * 0.005;
                mu_y += uy * 0.005;
            }
        }

        let dx = x - mu_x;
        let dy = y - mu_y;
        let det = (vx * vy - cxy * cxy).max(1e-7);
        let inv_det = 1.0 / det;
        let quad = (vy * dx * dx - 2.0 * cxy * dx * dy + vx * dy * dy) * inv_det;
        -0.5 * quad
    }

    /// Update per-key + posture mean & 2x2 covariance when a known alphabetic word commits cleanly.
    pub fn observe_committed_word(
        &mut self,
        layout: &KeyboardLayout,
        canonical_lower: &str,
        taps: &[(f32, f32)],
    ) {
        if !self.enabled || canonical_lower.len() < 3 || canonical_lower.len() != taps.len() {
            return;
        }
        let p = self.current_posture.idx();
        let base_vx = layout.sigma_x * layout.sigma_x;
        let base_vy = layout.sigma_y * layout.sigma_y;

        for (b, &(tx, ty)) in canonical_lower.bytes().zip(taps.iter()) {
            if !b.is_ascii_lowercase() {
                continue;
            }
            let idx = (b - b'a') as usize;
            if let Some((kx, ky)) = layout.key_center_for_char(b as char) {
                let err_x = tx - kx;
                let err_y = ty - ky;
                if err_x.abs() <= OUTLIER_GATE_X && err_y.abs() <= OUTLIER_GATE_Y {
                    // 1. Update legacy offset array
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

                    // 2. Update posture-specific per-key 2x2 Gaussian
                    let km = &mut self.key_models[p][idx];
                    let prev_dx = km.dx;
                    let prev_dy = km.dy;
                    let a = if km.count == 0 { 0.25 } else { EMA_ALPHA };
                    km.dx = ((1.0 - a) * km.dx + a * err_x).clamp(-MAX_OFFSET_X, MAX_OFFSET_X);
                    km.dy = ((1.0 - a) * km.dy + a * err_y).clamp(-MAX_OFFSET_Y, MAX_OFFSET_Y);
                    let rx = err_x - prev_dx;
                    let ry = err_y - prev_dy;
                    km.var_x = ((1.0 - COV_ALPHA) * km.var_x + COV_ALPHA * (rx * rx))
                        .clamp(base_vx * 0.55, base_vx * 2.1);
                    km.var_y = ((1.0 - COV_ALPHA) * km.var_y + COV_ALPHA * (ry * ry))
                        .clamp(base_vy * 0.55, base_vy * 2.1);
                    let max_c = (km.var_x * km.var_y).sqrt() * 0.55;
                    km.cov_xy = ((1.0 - COV_ALPHA) * km.cov_xy + COV_ALPHA * (rx * ry))
                        .clamp(-max_c, max_c);
                    km.count = km.count.saturating_add(1);

                    // 3. Update posture-level global prior
                    let pm = &mut self.posture_priors[p];
                    let pa = 0.03_f32;
                    let p_rx = err_x - pm.dx;
                    let p_ry = err_y - pm.dy;
                    pm.dx = ((1.0 - pa) * pm.dx + pa * err_x).clamp(-MAX_OFFSET_X, MAX_OFFSET_X);
                    pm.dy = ((1.0 - pa) * pm.dy + pa * err_y).clamp(-MAX_OFFSET_Y, MAX_OFFSET_Y);
                    pm.var_x = ((1.0 - pa) * pm.var_x + pa * (p_rx * p_rx))
                        .clamp(base_vx * 0.65, base_vx * 1.9);
                    pm.var_y = ((1.0 - pa) * pm.var_y + pa * (p_ry * p_ry))
                        .clamp(base_vy * 0.65, base_vy * 1.9);
                    let p_mc = (pm.var_x * pm.var_y).sqrt() * 0.50;
                    pm.cov_xy = ((1.0 - pa) * pm.cov_xy + pa * (p_rx * p_ry)).clamp(-p_mc, p_mc);
                    pm.count = pm.count.saturating_add(1);
                }
            }
        }
    }

    pub fn export_json(&self) -> String {
        let mut s = String::with_capacity(1280);
        s.push_str("{\"enabled\":");
        s.push_str(if self.enabled { "true" } else { "false" });
        s.push_str(",\"elliptical\":");
        s.push_str(if self.elliptical_enabled { "true" } else { "false" });
        s.push_str(",\"posture\":\"");
        s.push_str(self.current_posture.name());
        s.push_str("\",\"keys\":[");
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
                    let cdx = dx.clamp(-MAX_OFFSET_X, MAX_OFFSET_X);
                    let cdy = dy.clamp(-MAX_OFFSET_Y, MAX_OFFSET_Y);
                    self.offsets[idx] = (cdx, cdy);
                    self.counts[idx] = n;
                    for post in 0..3 {
                        self.key_models[post][idx].dx = cdx;
                        self.key_models[post][idx].dy = cdy;
                        self.key_models[post][idx].count = n;
                    }
                }
            }
        }
    }
}
