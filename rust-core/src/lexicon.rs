//! Bitmask-POPCNT Succinct Arena Trie (`20 bytes/node`, 5.8x smaller than pointer tries)
//! + 20,800+ Word Morphological Stem Expander + Trigram/Bigram Pre-Tap Next-Word Predictor.

use crate::corpus_words::CORPUS_FREQ_WORDS;
use crate::dict_data::{
    ADJ_E, ADJ_GRAD, ADJ_LY, ADJ_Y, BIGRAMS, CONTRACTIONS_AND_CASING, DEFAULT_SNIPPETS,
    EMOJI_SHORTCODES, EXTRA_NOUNS_20K, NESS_LESS_FUL_ROOTS, NOUNS_ES, NOUNS_PLAIN, NOUNS_Y,
    PLAIN_WORDS, PREFIX_FAMILIES, TRIGRAMS, VERBS_DOUBLE, VERBS_PLAIN, VERBS_SIBILANT,
    VERBS_SILENT_E, VERBS_Y, WORD_EMOJI_HINTS,
};
use crate::personal_lm::PersonalLM;

pub const NO_WORD: u32 = u32::MAX;

/// 20-byte zero-padding Succinct Trie Node (`POPCNT` child indexing into `edge_pool`).
#[derive(Clone, Copy)]
pub struct TrieNode {
    pub child_mask: u32,
    pub edge_offset: u32,
    pub word_id: u32,
    pub best_completion_id: u32,
    pub max_subtree_score: f32,
}

impl TrieNode {
    #[inline]
    fn empty() -> Self {
        Self {
            child_mask: 0,
            edge_offset: 0,
            word_id: NO_WORD,
            best_completion_id: NO_WORD,
            max_subtree_score: f32::NEG_INFINITY,
        }
    }
}

#[derive(Clone)]
pub struct WordEntry {
    pub canonical: String,
    pub display: String,
    pub log_freq: f32,
    pub is_user_word: bool,
    pub collapsed_len: u8,
    pub has_double_letter: bool,
}

pub struct Lexicon {
    pub nodes: Vec<TrieNode>,
    pub edge_pool: Vec<u32>,
    pub words: Vec<WordEntry>,
    pub swipe_buckets: Vec<Vec<u32>>,
    pub snippets: Vec<(String, String)>,
}

impl Lexicon {
    pub fn new() -> Self {
        let mut lex = Self {
            nodes: Vec::with_capacity(68_000),
            edge_pool: Vec::with_capacity(150_000),
            words: Vec::with_capacity(34_000),
            swipe_buckets: vec![Vec::new(); 26 * 26],
            snippets: DEFAULT_SNIPPETS
                .iter()
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        lex.nodes.push(TrieNode::empty()); // root = 0

        let mut rank = 0usize;
        let mut add = |w: &str, penalty: f32| {
            let base_lf = -0.34 * ((rank as f32 + 1.0).ln()) - penalty;
            rank += 1;
            let disp = Self::default_display(w);
            let disp_owned = disp.unwrap_or(w).to_string();
            lex.insert_word(w, &disp_owned, base_lf, false);
        };

        // Load real conversational frequency-ranked 25,000-word English corpus first!
        for w in CORPUS_FREQ_WORDS.split_whitespace() {
            add(w, 0.0);
        }
        // Then layer tech/slang/brand/morphological terms (keeping higher frequency if already present)
        for w in PLAIN_WORDS.split_whitespace() {
            add(w, 0.0);
        }
        for v in VERBS_PLAIN.split_whitespace() {
            add(v, 0.0);
            add(&format!("{}s", v), 0.18);
            add(&format!("{}ed", v), 0.16);
            add(&format!("{}ing", v), 0.14);
            add(&format!("{}er", v), 0.42);
        }
        for v in VERBS_SILENT_E.split_whitespace() {
            let stem = &v[..v.len() - 1];
            add(v, 0.0);
            add(&format!("{}s", v), 0.18);
            add(&format!("{}d", v), 0.16);
            add(&format!("{}ing", stem), 0.14);
            add(&format!("{}r", v), 0.42);
        }
        for v in VERBS_SIBILANT.split_whitespace() {
            add(v, 0.0);
            add(&format!("{}es", v), 0.20);
            add(&format!("{}ed", v), 0.18);
            add(&format!("{}ing", v), 0.15);
        }
        for v in VERBS_Y.split_whitespace() {
            let stem = &v[..v.len() - 1];
            add(v, 0.0);
            add(&format!("{}ies", stem), 0.20);
            add(&format!("{}ied", stem), 0.18);
            add(&format!("{}ing", v), 0.15);
        }
        for v in VERBS_DOUBLE.split_whitespace() {
            let last = &v[v.len() - 1..];
            add(v, 0.0);
            add(&format!("{}s", v), 0.18);
            add(&format!("{}{}ed", v, last), 0.18);
            add(&format!("{}{}ing", v, last), 0.15);
        }
        for n in NOUNS_PLAIN.split_whitespace() {
            add(n, 0.05);
            add(&format!("{}s", n), 0.20);
        }
        for n in NOUNS_Y.split_whitespace() {
            let stem = &n[..n.len() - 1];
            add(n, 0.05);
            add(&format!("{}ies", stem), 0.22);
        }
        for n in NOUNS_ES.split_whitespace() {
            add(n, 0.05);
            add(&format!("{}es", n), 0.22);
        }
        for a in ADJ_GRAD.split_whitespace() {
            add(a, 0.05);
            add(&format!("{}er", a), 0.30);
            add(&format!("{}est", a), 0.36);
            add(&format!("{}ly", a), 0.20);
            add(&format!("{}ness", a), 0.48);
        }
        for a in ADJ_E.split_whitespace() {
            add(a, 0.05);
            add(&format!("{}r", a), 0.30);
            add(&format!("{}st", a), 0.36);
            add(&format!("{}ly", a), 0.20);
            add(&format!("{}ness", a), 0.48);
        }
        for a in ADJ_Y.split_whitespace() {
            let stem = &a[..a.len() - 1];
            add(a, 0.05);
            add(&format!("{}ier", stem), 0.32);
            add(&format!("{}iest", stem), 0.38);
            add(&format!("{}ily", stem), 0.26);
            add(&format!("{}iness", stem), 0.50);
        }
        for a in ADJ_LY.split_whitespace() {
            add(a, 0.08);
            add(&format!("{}ly", a), 0.18);
        }
        for n in EXTRA_NOUNS_20K.split_whitespace() {
            add(n, 0.14);
            add(&format!("{}s", n), 0.28);
        }
        const SKIP_FUL: &[&str] = &[
            "home", "wire", "seam", "effort", "spot", "flaw", "end", "count", "breath", "cloud",
            "star", "sun", "moon", "wind", "rain", "snow", "bone", "blood", "sweat", "word",
        ];
        for b in NESS_LESS_FUL_ROOTS.split_whitespace() {
            add(&format!("{}less", b), 0.24);
            add(&format!("{}lessly", b), 0.38);
            add(&format!("{}lessness", b), 0.52);
            if !SKIP_FUL.contains(&b) {
                add(&format!("{}ful", b), 0.22);
                add(&format!("{}fully", b), 0.32);
                add(&format!("{}fulness", b), 0.50);
            }
        }
        for &(pref, bases) in PREFIX_FAMILIES {
            for b in bases.split_whitespace() {
                let pb = format!("{}{}", pref, b);
                add(&pb, 0.20);
                let skip_inflect = pb.ends_with('s')
                    || pb.ends_with("ed")
                    || pb.ends_with("en")
                    || pb.ends_with("ing")
                    || pb.ends_with("ly")
                    || pb.ends_with("able")
                    || pb.ends_with("ness")
                    || pb.ends_with("ion")
                    || pb.ends_with("ment");
                if !skip_inflect {
                    add(&format!("{}s", pb), 0.32);
                    if let Some(stem) = pb.strip_suffix('e') {
                        add(&format!("{}d", pb), 0.32);
                        add(&format!("{}ing", stem), 0.30);
                    } else {
                        add(&format!("{}ed", pb), 0.32);
                        add(&format!("{}ing", pb), 0.30);
                    }
                }
            }
        }

        for &(raw_key, formatted) in CONTRACTIONS_AND_CASING {
            lex.insert_word(raw_key, formatted, -0.42, false);
        }

        for bucket in &mut lex.swipe_buckets {
            bucket.sort_by(|&a, &b| {
                lex.words[b as usize]
                    .log_freq
                    .partial_cmp(&lex.words[a as usize].log_freq)
                    .unwrap_or(core::cmp::Ordering::Equal)
            });
            bucket.shrink_to_fit();
        }

        lex.compact_edges();
        lex.nodes.shrink_to_fit();
        lex.words.shrink_to_fit();
        lex
    }

    /// Compacts `edge_pool` after bulk trie construction so zero temporary slack remains.
    pub fn compact_edges(&mut self) {
        let total_live: usize = self
            .nodes
            .iter()
            .map(|n| n.child_mask.count_ones() as usize)
            .sum();
        let mut tight = Vec::with_capacity(total_live + 64);
        for node in &mut self.nodes {
            let cnt = node.child_mask.count_ones() as usize;
            if cnt == 0 {
                node.edge_offset = 0;
                continue;
            }
            let old_off = node.edge_offset as usize;
            let new_off = tight.len() as u32;
            tight.extend_from_slice(&self.edge_pool[old_off..old_off + cnt]);
            node.edge_offset = new_off;
        }
        self.edge_pool = tight;
    }

    #[inline]
    pub fn child_at(&self, node_idx: usize, letter_idx: usize) -> usize {
        let node = &self.nodes[node_idx];
        let bit = 1u32 << letter_idx;
        if (node.child_mask & bit) == 0 {
            return 0;
        }
        let rank = (node.child_mask & (bit - 1)).count_ones() as usize;
        self.edge_pool[node.edge_offset as usize + rank] as usize
    }

    fn default_display(raw: &str) -> Option<&'static str> {
        for &(k, v) in CONTRACTIONS_AND_CASING {
            if k == raw {
                return Some(v);
            }
        }
        None
    }

    pub fn insert_word(&mut self, raw_alpha: &str, display: &str, log_freq: f32, is_user_word: bool) {
        let mut clean = String::with_capacity(raw_alpha.len());
        for ch in raw_alpha.chars() {
            if ch.is_ascii_alphabetic() {
                clean.push(ch.to_ascii_lowercase());
            }
        }
        if clean.is_empty() {
            return;
        }

        if let Some(existing_id) = self.exact_word_id(&clean) {
            let entry = &mut self.words[existing_id as usize];
            if is_user_word || log_freq > entry.log_freq {
                entry.display = display.to_string();
                entry.log_freq = entry.log_freq.max(log_freq);
                entry.is_user_word |= is_user_word;
            }
            return;
        }

        let bytes = clean.as_bytes();
        let mut collapsed_len = 1u8;
        let mut has_double = false;
        for i in 1..bytes.len() {
            if bytes[i] != bytes[i - 1] {
                collapsed_len = collapsed_len.saturating_add(1);
            } else {
                has_double = true;
            }
        }

        let word_id = self.words.len() as u32;
        self.words.push(WordEntry {
            canonical: clean.clone(),
            display: display.to_string(),
            log_freq,
            is_user_word,
            collapsed_len,
            has_double_letter: has_double,
        });

        if bytes.len() >= 2 {
            let b_idx = ((bytes[0] - b'a') as usize) * 26 + ((bytes[bytes.len() - 1] - b'a') as usize);
            self.swipe_buckets[b_idx].push(word_id);
        }

        let mut curr = 0usize;
        if log_freq > self.nodes[curr].max_subtree_score {
            self.nodes[curr].max_subtree_score = log_freq;
            self.nodes[curr].best_completion_id = word_id;
        }

        for &b in bytes {
            let letter_idx = (b - b'a') as usize;
            let existing_child = self.child_at(curr, letter_idx);
            let next = if existing_child != 0 {
                existing_child
            } else {
                let new_node_idx = self.nodes.len();
                self.nodes.push(TrieNode::empty());

                let old_mask = self.nodes[curr].child_mask;
                let bit = 1u32 << letter_idx;
                let old_count = old_mask.count_ones() as usize;
                let insert_rank = (old_mask & (bit - 1)).count_ones() as usize;
                let old_off = self.nodes[curr].edge_offset as usize;
                let new_off = self.edge_pool.len();

                for r in 0..insert_rank {
                    let v = self.edge_pool[old_off + r];
                    self.edge_pool.push(v);
                }
                self.edge_pool.push(new_node_idx as u32);
                for r in insert_rank..old_count {
                    let v = self.edge_pool[old_off + r];
                    self.edge_pool.push(v);
                }
                self.nodes[curr].child_mask = old_mask | bit;
                self.nodes[curr].edge_offset = new_off as u32;
                new_node_idx
            };

            curr = next;
            if log_freq > self.nodes[curr].max_subtree_score {
                self.nodes[curr].max_subtree_score = log_freq;
                self.nodes[curr].best_completion_id = word_id;
            }
        }
        self.nodes[curr].word_id = word_id;
    }

    /// Removes a word from the trie and swipe buckets so it is never matched or suggested again.
    pub fn remove_word(&mut self, raw_alpha: &str) {
        let mut clean = String::with_capacity(raw_alpha.len());
        for ch in raw_alpha.chars() {
            if ch.is_ascii_alphabetic() {
                clean.push(ch.to_ascii_lowercase());
            }
        }
        if clean.is_empty() {
            return;
        }
        let Some(node_idx) = self.walk_prefix(&clean) else {
            return;
        };
        let wid = self.nodes[node_idx].word_id;
        if wid == NO_WORD {
            return;
        }
        self.nodes[node_idx].word_id = NO_WORD;
        if let Some(entry) = self.words.get_mut(wid as usize) {
            entry.log_freq = f32::NEG_INFINITY;
            entry.is_user_word = false;
        }
        let bytes = clean.as_bytes();
        if bytes.len() >= 2 {
            let b_idx = ((bytes[0] - b'a') as usize) * 26 + ((bytes[bytes.len() - 1] - b'a') as usize);
            if let Some(bucket) = self.swipe_buckets.get_mut(b_idx) {
                bucket.retain(|&id| id != wid);
            }
        }
        let mut curr = 0usize;
        if self.nodes[curr].best_completion_id == wid {
            self.nodes[curr].best_completion_id = NO_WORD;
        }
        for &b in bytes {
            let next = self.child_at(curr, (b - b'a') as usize);
            if next == 0 {
                break;
            }
            curr = next;
            if self.nodes[curr].best_completion_id == wid {
                self.nodes[curr].best_completion_id = NO_WORD;
            }
        }
    }

    /// Returns a slice of active dictionary display words (starting at `offset`, up to `limit`).
    pub fn active_words_slice(&self, offset: usize, limit: usize) -> Vec<&str> {
        self.words
            .iter()
            .filter(|w| w.log_freq.is_finite())
            .skip(offset)
            .take(limit)
            .map(|w| w.display.as_str())
            .collect()
    }

    pub fn set_snippet(&mut self, trigger: &str, expansion: &str) {
        let t = trigger.trim();
        if t.is_empty() {
            return;
        }
        if let Some(existing) = self.snippets.iter_mut().find(|(k, _)| k == t) {
            existing.1 = expansion.to_string();
        } else {
            self.snippets.push((t.to_string(), expansion.to_string()));
        }
    }

    pub fn lookup_snippet(&self, token: &str) -> Option<&str> {
        self.snippets
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(token))
            .map(|(_, v)| v.as_str())
    }

    pub fn lookup_emoji_shortcode(&self, inner: &str) -> Option<&'static str> {
        let key = inner.to_ascii_lowercase();
        EMOJI_SHORTCODES
            .iter()
            .find(|&&(k, _)| k == key)
            .map(|&(_, v)| v)
    }

    pub fn lookup_word_emoji_hint(&self, word_lower: &str) -> Option<&'static str> {
        WORD_EMOJI_HINTS
            .iter()
            .find(|&&(k, _)| k == word_lower)
            .map(|&(_, v)| v)
    }

    #[inline]
    pub fn exact_word_id(&self, lower_ascii: &str) -> Option<u32> {
        let node = self.walk_prefix(lower_ascii)?;
        let wid = self.nodes[node].word_id;
        if wid == NO_WORD {
            None
        } else {
            Some(wid)
        }
    }

    #[inline]
    pub fn walk_prefix(&self, lower_ascii: &str) -> Option<usize> {
        let mut curr = 0usize;
        for b in lower_ascii.bytes() {
            if !b.is_ascii_lowercase() {
                return None;
            }
            let next = self.child_at(curr, (b - b'a') as usize);
            if next == 0 {
                return None;
            }
            curr = next;
        }
        Some(curr)
    }

    #[inline]
    pub fn bigram_boost(&self, prev_lower: Option<&str>, candidate_lower: &str) -> f32 {
        let Some(prev) = prev_lower else {
            return 0.0;
        };
        for &(p, n, boost) in BIGRAMS {
            if p == prev && n == candidate_lower {
                return boost;
            }
        }
        0.0
    }

    /// Predict top-3 pre-tap next words before the user touches the next key!
    /// Combines Personal Adaptive User Bigrams + Trigrams + Bigrams + Sentence Starters.
    pub fn predict_next_words(
        &self,
        prev2_lower: Option<&str>,
        prev1_lower: Option<&str>,
        personal_lm: &PersonalLM,
        sentence_start: bool,
    ) -> Vec<String> {
        if sentence_start || prev1_lower.is_none() {
            return vec!["I".to_string(), "The".to_string(), "Hey".to_string()];
        }
        let p1 = prev1_lower.unwrap();
        let mut scored: Vec<(String, f32)> = Vec::with_capacity(12);

        // 1. User's own learned personal transitions get highest priority
        personal_lm.top_next_for(p1, &mut scored);

        // 2. Trigram context (`prev2 + prev1 -> next`, e.g. `"on" + "my" -> "way"`)
        if let Some(p2) = prev2_lower {
            for &(t2, t1, nxt) in TRIGRAMS {
                if t2 == p2 && t1 == p1 {
                    scored.push((nxt.to_string(), 3.6));
                }
            }
        }

        // 3. Static conversational bigrams (`"thank" -> "you"`, `"going" -> "to"`)
        for &(bp, bn, boost) in BIGRAMS {
            if bp == p1 {
                let disp = Self::default_display(bn).unwrap_or(bn).to_string();
                scored.push((disp, boost));
            }
        }

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal));

        let mut out: Vec<String> = Vec::with_capacity(3);
        for (w, _) in scored {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(&w)) {
                out.push(w);
                if out.len() >= 3 {
                    break;
                }
            }
        }
        for fallback in ["the", "to", "and"] {
            if out.len() >= 3 {
                break;
            }
            if !out.iter().any(|x| x.eq_ignore_ascii_case(fallback)) {
                out.push(fallback.to_string());
            }
        }
        out
    }

    /// Total heap bytes used by succinct trie + edge pool + word metadata + swipe buckets.
    pub fn approx_ram_bytes(&self) -> usize {
        let nodes_b = self.nodes.capacity() * core::mem::size_of::<TrieNode>();
        let edges_b = self.edge_pool.capacity() * core::mem::size_of::<u32>();
        let words_b = self.words.capacity() * core::mem::size_of::<WordEntry>();
        let buckets_b: usize = self.swipe_buckets.iter().map(|b| b.capacity() * 4).sum();
        nodes_b + edges_b + words_b + buckets_b
    }
}
