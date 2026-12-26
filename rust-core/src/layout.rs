//! Keyboard geometry, normalized hit targets, secondary long-press symbols,
//! and 2D anisotropic Gaussian touch scoring.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShiftState {
    Lower,
    ShiftOnce,
    CapsLock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Char(char),
    Shift,
    Backspace,
    SymbolsToggle,
    Globe,
    Space,
    Return,
}

#[derive(Clone, Copy, Debug)]
pub struct KeyCap {
    pub kind: KeyKind,
    pub label_lower: char,
    pub label_upper: char,
    pub secondary: Option<char>,
    /// Left edge in normalized [0.0, 1.0] width
    pub x: f32,
    /// Top edge in normalized [0.0, 1.0] height
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub cx: f32,
    pub cy: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OneHandedMode {
    Full = 0,
    Left = 1,
    Right = 2,
}

#[derive(Clone, Debug)]
pub struct KeyboardLayout {
    pub show_number_row: bool,
    pub symbols_mode: bool,
    pub one_handed: OneHandedMode,
    pub keys: Vec<KeyCap>,
    /// Anisotropic horizontal Gaussian sigma (thumbs miss wider horizontally)
    pub sigma_x: f32,
    /// Anisotropic vertical Gaussian sigma
    pub sigma_y: f32,
}

impl KeyboardLayout {
    pub fn new(show_number_row: bool, symbols_mode: bool) -> Self {
        let mut layout = Self {
            show_number_row,
            symbols_mode,
            one_handed: OneHandedMode::Full,
            keys: Vec::with_capacity(44),
            sigma_x: 0.056,
            sigma_y: 0.072,
        };
        layout.rebuild();
        layout
    }

    pub fn rebuild(&mut self) {
        self.keys.clear();
        // Exact Apple iOS Portrait Keyboard proportions (measured 1:1 from iPhone UIKeyboard):
        // 4-row canvas = 227pt (7pt top/bottom edge pad, 4 x 45pt keys, 3 x 11pt vertical row gaps)
        // 5-row canvas = 271pt (7pt top/bottom edge pad, 5 x 43.4pt keys, 4 x 10pt vertical gaps)
        let (v_pad_edge, v_gap, row_h) = if self.show_number_row {
            (7.0_f32 / 271.0, 10.0_f32 / 271.0, 43.4_f32 / 271.0)
        } else {
            (7.0_f32 / 227.0, 11.0_f32 / 227.0, 45.0_f32 / 227.0)
        };
        self.sigma_y = (row_h + v_gap) * 0.33;

        // Horizontal metrics: 1.485% outer margin (~6.5pt), 1.345% inter-key gap (~6pt),
        // identical letter key width (8.4925%) across Rows 1, 2, and 3 so Z..M align directly under S..K.
        let margin_x = 0.01485_f32;
        let h_gap = 0.01345_f32;
        let alpha_kw = (1.0 - 2.0 * margin_x - 9.0 * h_gap) / 10.0;

        let mut row_idx = 0usize;
        let row_y = |idx: usize| -> f32 { v_pad_edge + (idx as f32) * (row_h + v_gap) };

        // Optional permanent top number row
        if self.show_number_row {
            let nums: [(char, Option<char>); 10] = [
                ('1', Some('!')), ('2', Some('@')), ('3', Some('#')), ('4', Some('$')), ('5', Some('%')),
                ('6', Some('^')), ('7', Some('&')), ('8', Some('*')), ('9', Some('(')), ('0', Some(')')),
            ];
            self.push_fixed_pitch_row(&nums, row_y(row_idx), row_h, alpha_kw, h_gap);
            row_idx += 1;
        }

        if !self.symbols_mode {
            // Row 1: Q W E R T Y U I O P (10 keys)
            let row1: [(char, Option<char>); 10] = [
                ('q', Some('1')), ('w', Some('2')), ('e', Some('3')), ('r', Some('4')), ('t', Some('5')),
                ('y', Some('6')), ('u', Some('7')), ('i', Some('8')), ('o', Some('9')), ('p', Some('0')),
            ];
            self.push_fixed_pitch_row(&row1, row_y(row_idx), row_h, alpha_kw, h_gap);
            row_idx += 1;

            // Row 2: A S D F G H J K L (9 keys centered with identical key width & gap)
            let row2: [(char, Option<char>); 9] = [
                ('a', Some('@')), ('s', Some('#')), ('d', Some('$')),
                ('f', Some('%')), ('g', Some('&')), ('h', Some('-')),
                ('j', Some('+')), ('k', Some('(')), ('l', Some(')')),
            ];
            self.push_fixed_pitch_row(&row2, row_y(row_idx), row_h, alpha_kw, h_gap);
            row_idx += 1;

            // Row 3: Shift + Z X C V B N M (aligned directly under S..K) + Backspace
            let y3 = row_y(row_idx);
            let side_w = 0.11465_f32;
            self.push_special(KeyKind::Shift, '^', '^', margin_x, y3, side_w, row_h);
            let row3: [(char, Option<char>); 7] = [
                ('z', Some('*')), ('x', Some('"')), ('c', Some('\'')),
                ('v', Some(':')), ('b', Some(';')), ('n', Some('!')),
                ('m', Some('?')),
            ];
            self.push_fixed_pitch_row(&row3, y3, row_h, alpha_kw, h_gap);
            self.push_special(KeyKind::Backspace, '<', '<', 1.0 - margin_x - side_w, y3, side_w, row_h);
            row_idx += 1;
        } else {
            // Symbols mode layer (123) matching iOS 123 layout
            let srow1: [(char, Option<char>); 10] = [
                ('1', None), ('2', None), ('3', None), ('4', None), ('5', None),
                ('6', None), ('7', None), ('8', None), ('9', None), ('0', Some('+')),
            ];
            self.push_fixed_pitch_row(&srow1, row_y(row_idx), row_h, alpha_kw, h_gap);
            row_idx += 1;

            let srow2: [(char, Option<char>); 10] = [
                ('-', Some('_')), ('/', None), (':', None), (';', None), ('(', None),
                (')', None), ('$', None), ('&', None), ('@', None), ('"', None),
            ];
            self.push_fixed_pitch_row(&srow2, row_y(row_idx), row_h, alpha_kw, h_gap);
            row_idx += 1;

            let y3 = row_y(row_idx);
            let side_w = 0.11465_f32;
            self.push_special(KeyKind::Shift, '#', '#', margin_x, y3, side_w, row_h);
            // Native iOS 5 wide punctuation keys (. , ? ! ') between #+= and Backspace
            let srow3: [(char, Option<char>); 5] = [
                ('.', None), (',', None), ('?', None), ('!', None), ('\'', None),
            ];
            let s3_start = 0.1624125_f32;
            let s3_total = 1.0 - 2.0 * s3_start;
            self.push_alpha_row(&srow3, y3, row_h, s3_start, s3_total);
            self.push_special(KeyKind::Backspace, '<', '<', 1.0 - margin_x - side_w, y3, side_w, row_h);
            row_idx += 1;
        }

        // Row 4: Exact modern iPhone Face ID bottom key row: 123 (23.14%) | space (47.78%) | return (23.14%)
        // (Emoji/Globe lives in the 75pt system/PWA chin underneath Row 4)
        let y4 = row_y(row_idx);
        let corner_w = 0.23142_f32;
        let space_x = margin_x + corner_w + margin_x;
        let space_w = 1.0 - 2.0 * space_x;
        self.push_special(KeyKind::SymbolsToggle, '1', 'A', margin_x, y4, corner_w, row_h);
        self.push_special(KeyKind::Space, ' ', ' ', space_x, y4, space_w, row_h);
        self.push_special(KeyKind::Return, '\n', '\n', 1.0 - margin_x - corner_w, y4, corner_w, row_h);

        // Apply One-Handed horizontal docking scale (82% width anchored Left or Right for Pro Max reach)
        let (x_offset, x_scale) = match self.one_handed {
            OneHandedMode::Full => (0.0_f32, 1.0_f32),
            OneHandedMode::Left => (0.0_f32, 0.82_f32),
            OneHandedMode::Right => (0.18_f32, 0.82_f32),
        };
        self.sigma_x = 0.056 * x_scale;
        if x_scale < 0.999 {
            for k in &mut self.keys {
                k.x = x_offset + k.x * x_scale;
                k.w *= x_scale;
                k.cx = k.x + k.w * 0.5;
            }
        }
    }

    fn push_fixed_pitch_row(&mut self, items: &[(char, Option<char>)], y: f32, h: f32, kw: f32, gap: f32) {
        let n = items.len() as f32;
        let total_w = n * kw + (n - 1.0) * gap;
        let start_x = (1.0 - total_w) * 0.5;
        for (i, &(ch, sec)) in items.iter().enumerate() {
            let x = start_x + (i as f32) * (kw + gap);
            self.keys.push(KeyCap {
                kind: KeyKind::Char(ch),
                label_lower: ch,
                label_upper: ch.to_ascii_uppercase(),
                secondary: sec,
                x,
                y,
                w: kw,
                h,
                cx: x + kw * 0.5,
                cy: y + h * 0.5,
            });
        }
    }

    fn push_uniform_row(&mut self, pairs: &[(char, char)], y: f32, h: f32, start_x: f32, total_w: f32) {
        let gap = 0.008_f32;
        let n = pairs.len() as f32;
        let kw = (total_w - gap * (n + 1.0)) / n;
        for (i, &(ch, sec)) in pairs.iter().enumerate() {
            let x = start_x + gap + (i as f32) * (kw + gap);
            self.keys.push(KeyCap {
                kind: KeyKind::Char(ch),
                label_lower: ch,
                label_upper: ch,
                secondary: Some(sec),
                x,
                y,
                w: kw,
                h,
                cx: x + kw * 0.5,
                cy: y + h * 0.5,
            });
        }
    }

    fn push_alpha_row(&mut self, items: &[(char, Option<char>)], y: f32, h: f32, start_x: f32, total_w: f32) {
        let gap = 0.010_f32;
        let n = items.len() as f32;
        let kw = (total_w - gap * (n - 1.0)) / n;
        for (i, &(ch, sec)) in items.iter().enumerate() {
            let x = start_x + (i as f32) * (kw + gap);
            self.keys.push(KeyCap {
                kind: KeyKind::Char(ch),
                label_lower: ch,
                label_upper: ch.to_ascii_uppercase(),
                secondary: sec,
                x,
                y,
                w: kw,
                h,
                cx: x + kw * 0.5,
                cy: y + h * 0.5,
            });
        }
    }

    fn push_special(&mut self, kind: KeyKind, lo: char, hi: char, x: f32, y: f32, w: f32, h: f32) {
        self.keys.push(KeyCap {
            kind,
            label_lower: lo,
            label_upper: hi,
            secondary: None,
            x,
            y,
            w,
            h,
            cx: x + w * 0.5,
            cy: y + h * 0.5,
        });
    }

    /// Find the geometrically nearest key for immediate visual preview / special keys.
    pub fn nearest_key(&self, x: f32, y: f32) -> &KeyCap {
        let mut best = &self.keys[0];
        let mut best_d2 = f32::MAX;
        for k in &self.keys {
            // Distance to clamped box interior + slight center bias so wide spacebar works across its whole span
            let clamped_x = x.clamp(k.x, k.x + k.w);
            let clamped_y = y.clamp(k.y, k.y + k.h);
            let dx_box = x - clamped_x;
            let dy_box = y - clamped_y;
            let dx_c = (x - k.cx) * 0.12;
            let dy_c = (y - k.cy) * 0.12;
            let d2 = dx_box * dx_box + dy_box * dy_box + dx_c * dx_c + dy_c * dy_c;
            if d2 < best_d2 {
                best_d2 = d2;
                best = k;
            }
        }
        best
    }

    /// Return top alphabetic key candidates and their 2D Gaussian log-probabilities for `(x, y)`,
    /// using the Posture- & Travel-Aware Elliptical Touch Model (Hierarchical Spatial Backoff
    /// + Rotational Dual Gaussian) when `calibrator` is provided.
    pub fn spatial_alpha_distribution_elliptical(
        &self,
        x: f32,
        y: f32,
        calibrator: Option<&crate::calibration::ThumbCalibrator>,
        prev_tap: Option<(f32, f32)>,
    ) -> Vec<(char, f32)> {
        let mut out = Vec::with_capacity(8);

        for k in &self.keys {
            if let KeyKind::Char(ch) = k.kind {
                if ch.is_ascii_alphabetic() {
                    let lo = ch.to_ascii_lowercase();
                    let idx = (lo as u8 - b'a') as usize;
                    let log_p = if let Some(cal) = calibrator {
                        cal.elliptical_log_prob(idx, x, y, k.cx, k.cy, self.sigma_x, self.sigma_y, prev_tap)
                    } else {
                        let dx = x - k.cx;
                        let dy = y - k.cy;
                        -0.5 * (dx * dx / (self.sigma_x * self.sigma_x) + dy * dy / (self.sigma_y * self.sigma_y))
                    };
                    if log_p > -6.5 {
                        out.push((lo, log_p));
                    }
                }
            }
        }

        if out.is_empty() {
            let mut best_ch = 'e';
            let mut best_lp = f32::NEG_INFINITY;
            for k in &self.keys {
                if let KeyKind::Char(ch) = k.kind {
                    if ch.is_ascii_alphabetic() {
                        let lo = ch.to_ascii_lowercase();
                        let idx = (lo as u8 - b'a') as usize;
                        let log_p = if let Some(cal) = calibrator {
                            cal.elliptical_log_prob(idx, x, y, k.cx, k.cy, self.sigma_x, self.sigma_y, prev_tap)
                        } else {
                            let dx = x - k.cx;
                            let dy = y - k.cy;
                            -0.5 * (dx * dx / (self.sigma_x * self.sigma_x) + dy * dy / (self.sigma_y * self.sigma_y))
                        };
                        if log_p > best_lp {
                            best_lp = log_p;
                            best_ch = lo;
                        }
                    }
                }
            }
            out.push((best_ch, best_lp));
        }

        out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));
        out.truncate(6);
        out
    }

    /// Anchored Dynamic "Invisible" Key-Target Resizing (Gunawardana, Paek & Meek, ACM IUI 2010):
    /// Visually keys never move, and each key keeps a protected inner anchor core (58% W x 64% H)
    /// so deliberate center taps always produce their exact letter. Outside the anchor core
    /// (key edges and inter-key gaps), invisible hitboxes smoothly expand for the most probable
    /// next letters from the active trie prefix so border taps land on the intended letter live!
    pub fn resolve_anchored_dynamic_key(
        &self,
        x: f32,
        y: f32,
        prefix_lower: &str,
        lexicon: &crate::lexicon::Lexicon,
        calibrator: Option<&crate::calibration::ThumbCalibrator>,
        prev_tap: Option<(f32, f32)>,
    ) -> KeyCap {
        let geom = *self.nearest_key(x, y);
        // Only apply dynamic invisible target resizing to alphabetic keys (never hijack Space/Backspace/Shift/123)
        let KeyKind::Char(geom_ch) = geom.kind else {
            return geom;
        };
        if !geom_ch.is_ascii_alphabetic() {
            return geom;
        }

        // Anchor protection: if the tap landed inside the inner anchor core of the key, NEVER warp it!
        if (x - geom.cx).abs() <= geom.w * 0.29 && (y - geom.cy).abs() <= geom.h * 0.32 {
            return geom;
        }

        // Look up the current active prefix node in the succinct trie (or root if starting a word)
        let Some(prefix_node) = lexicon.walk_prefix(prefix_lower) else {
            return geom;
        };

        let mut best_key = geom;
        let mut best_score = f32::NEG_INFINITY;

        for k in &self.keys {
            let KeyKind::Char(ch) = k.kind else { continue };
            if !ch.is_ascii_alphabetic() {
                continue;
            }
            // Only consider keys physically close to the tap (adjacent edge/gap neighbors)
            let dx_raw = x - k.cx;
            let dy_raw = y - k.cy;
            let dist = (dx_raw * dx_raw + dy_raw * dy_raw).sqrt();
            if dist > 0.125 {
                continue;
            }

            let lo = ch.to_ascii_lowercase();
            let idx = (lo as u8 - b'a') as usize;
            let spatial_lp = if let Some(cal) = calibrator {
                cal.elliptical_log_prob(idx, x, y, k.cx, k.cy, self.sigma_x, self.sigma_y, prev_tap)
            } else {
                -0.5 * (dx_raw * dx_raw / (self.sigma_x * self.sigma_x)
                    + dy_raw * dy_raw / (self.sigma_y * self.sigma_y))
            };

            let child = lexicon.child_at(prefix_node, idx);
            let lm_prior = if child != 0 {
                // High-frequency continuation in the trie gets a gentle invisible hitbox expansion!
                let sub = lexicon.nodes[child].max_subtree_score;
                let norm_sub = if sub.is_finite() { (sub + 4.0).clamp(0.0, 4.0) } else { 0.0 };
                0.30 * norm_sub
            } else {
                // Dead-end letter (no English word starts with prefix + ch): shrink its gap territory
                -1.35
            };

            // Slight preference for the geometric nearest key so ties don't jitter
            let geom_tie = if lo == geom_ch.to_ascii_lowercase() { 0.18 } else { 0.0 };
            let total = spatial_lp + lm_prior + geom_tie;
            if total > best_score {
                best_score = total;
                best_key = *k;
            }
        }

        best_key
    }

    /// Return top alphabetic key candidates and their 2D Gaussian log-probabilities for `(x, y)`,
    /// incorporating optional per-key learned thumb centroid offsets.
    pub fn spatial_alpha_distribution_calibrated(
        &self,
        x: f32,
        y: f32,
        offsets: Option<&[(f32, f32); 26]>,
    ) -> Vec<(char, f32)> {
        let inv_2sx2 = 0.5 / (self.sigma_x * self.sigma_x);
        let inv_2sy2 = 0.5 / (self.sigma_y * self.sigma_y);
        let mut out = Vec::with_capacity(8);

        for k in &self.keys {
            if let KeyKind::Char(ch) = k.kind {
                if ch.is_ascii_alphabetic() {
                    let lo = ch.to_ascii_lowercase();
                    let idx = (lo as u8 - b'a') as usize;
                    let (ox, oy) = offsets.map_or((0.0, 0.0), |arr| arr[idx]);
                    let dx = x - (k.cx + ox);
                    let dy = y - (k.cy + oy);
                    let log_p = -(dx * dx * inv_2sx2 + dy * dy * inv_2sy2);
                    if log_p > -6.5 {
                        out.push((lo, log_p));
                    }
                }
            }
        }

        if out.is_empty() {
            let mut best_ch = 'e';
            let mut best_lp = f32::NEG_INFINITY;
            for k in &self.keys {
                if let KeyKind::Char(ch) = k.kind {
                    if ch.is_ascii_alphabetic() {
                        let lo = ch.to_ascii_lowercase();
                        let idx = (lo as u8 - b'a') as usize;
                        let (ox, oy) = offsets.map_or((0.0, 0.0), |arr| arr[idx]);
                        let dx = x - (k.cx + ox);
                        let dy = y - (k.cy + oy);
                        let log_p = -(dx * dx * inv_2sx2 + dy * dy * inv_2sy2);
                        if log_p > best_lp {
                            best_lp = log_p;
                            best_ch = lo;
                        }
                    }
                }
            }
            out.push((best_ch, best_lp));
        }

        out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));
        out.truncate(6);
        out
    }

    pub fn spatial_alpha_distribution(&self, x: f32, y: f32) -> Vec<(char, f32)> {
        self.spatial_alpha_distribution_calibrated(x, y, None)
    }

    /// Look up center `(cx, cy)` of an ASCII lowercase letter key (useful for synthetic fat-finger tests).
    pub fn key_center_for_char(&self, target: char) -> Option<(f32, f32)> {
        let t = target.to_ascii_lowercase();
        for k in &self.keys {
            if k.kind == KeyKind::Char(t) {
                return Some((k.cx, k.cy));
            }
        }
        None
    }
}
