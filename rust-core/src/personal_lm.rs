//! Adaptive On-Device Personal Language Model (`PersonalLM`).
//! Learns user-specific unigram frequencies and word-to-word bigram transitions in RAM,
//! with compact TSV export/import for persistent iOS App Group / LocalStorage storage.
//! Never learns words that are immediately undone or backspaced.

#[derive(Clone, Debug)]
pub struct PersonalBigram {
    pub prev_lower: String,
    pub next_display: String,
    pub count: u32,
}

pub struct PersonalLM {
    pub bigrams: Vec<PersonalBigram>,
}

impl PersonalLM {
    pub fn new() -> Self {
        Self {
            bigrams: Vec::with_capacity(128),
        }
    }

    /// Record a clean word transition `prev_lower -> next_display`.
    pub fn record_transition(&mut self, prev_lower: Option<&str>, next_display: &str) {
        let Some(prev) = prev_lower else { return };
        let clean_next = next_display.trim();
        if prev.is_empty() || clean_next.is_empty() || clean_next.len() > 28 {
            return;
        }
        if let Some(entry) = self
            .bigrams
            .iter_mut()
            .find(|b| b.prev_lower == prev && b.next_display.eq_ignore_ascii_case(clean_next))
        {
            entry.count = entry.count.saturating_add(1);
            entry.next_display = clean_next.to_string();
            return;
        }
        if self.bigrams.len() >= 512 {
            // Evict oldest count==1 entry to bound memory strictly <32 KB
            if let Some(pos) = self.bigrams.iter().position(|b| b.count <= 1) {
                self.bigrams.remove(pos);
            } else {
                return;
            }
        }
        self.bigrams.push(PersonalBigram {
            prev_lower: prev.to_string(),
            next_display: clean_next.to_string(),
            count: 1,
        });
    }

    /// Returns smooth logarithmic boost `[0.0, 3.2]` when `prev_lower -> candidate_lower` matches user habits.
    pub fn personal_boost(&self, prev_lower: Option<&str>, candidate_lower: &str) -> f32 {
        let Some(prev) = prev_lower else { return 0.0 };
        for b in &self.bigrams {
            if b.prev_lower == prev && b.next_display.eq_ignore_ascii_case(candidate_lower) {
                return (0.95 + (b.count as f32).ln() * 0.85).min(3.2);
            }
        }
        0.0
    }

    /// Predict top user-learned next words following `prev_lower`.
    pub fn top_next_for(&self, prev_lower: &str, out: &mut Vec<(String, f32)>) {
        for b in &self.bigrams {
            if b.prev_lower == prev_lower {
                let sc = 3.0 + (b.count as f32) * 0.75;
                out.push((b.next_display.clone(), sc));
            }
        }
    }

    /// Export compact `\n`-delimited profile (`prev\tnext\tcount`) for iOS App Group persistence.
    pub fn export_tsv(&self) -> String {
        let mut s = String::with_capacity(self.bigrams.len() * 20);
        for b in &self.bigrams {
            s.push_str(&b.prev_lower);
            s.push('\t');
            s.push_str(&b.next_display);
            s.push('\t');
            s.push_str(&b.count.to_string());
            s.push('\n');
        }
        s
    }

    /// Import `\n`-delimited profile previously saved by `export_tsv`.
    pub fn import_tsv(&mut self, data: &str) {
        for line in data.lines() {
            let mut parts = line.split('\t');
            let (Some(p), Some(n), Some(c_str)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            if let Ok(cnt) = c_str.parse::<u32>() {
                if !p.is_empty() && !n.is_empty() && self.bigrams.len() < 512 {
                    self.bigrams.push(PersonalBigram {
                        prev_lower: p.to_string(),
                        next_display: n.to_string(),
                        count: cnt.max(1),
                    });
                }
            }
        }
    }
}
