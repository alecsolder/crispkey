//! 2-Word Retroactive Contextual Beam Rescorer (inspired by VelociTap, Vertanen et al., CHI 2015).
//!
//! Keeps a lightweight 2-word hypothesis beam across word boundaries so that when the *next* word
//! strongly disambiguates the *previous* word (e.g. `were going` -> `we're going`, `its fine` -> `it's fine`,
//! `your welcome` -> `you're welcome`, `well see` -> `we'll see`, `more then` -> `more than`,
//! `there house` -> `their house`, `to much` -> `too much`), CrispKey retroactively fixes the pair
//! cleanly in a single edit while still allowing 1-tap undo or `↻` cycling!

/// High-precision contextual disambiguation pairs:
/// `(committed_prev_lower, replacement_prev_display, following_words_that_force_replacement)`
const RETRO_NEXT_RULES: &[(&str, &str, &[&str])] = &[
    (
        "were",
        "we're",
        &[
            "going", "gonna", "not", "getting", "having", "doing", "trying", "making", "taking",
            "working", "looking", "waiting", "coming", "leaving", "using", "playing", "watching",
            "eating", "talking", "thinking", "wondering", "hoping", "planning", "heading",
            "running", "walking", "driving", "staying", "living", "moving", "starting", "finishing",
            "building", "fixing", "testing", "checking", "meeting", "seeing", "feeling", "being",
            "back", "here", "there", "good", "fine", "ready", "almost", "about", "still", "done",
            "set", "close", "late", "early", "supposed", "able", "gonna", "definitely", "probably",
            "totally", "literally", "actually", "currently", "already", "so", "very", "really",
        ],
    ),
    (
        "its",
        "it's",
        &[
            "not", "a", "an", "the", "so", "very", "really", "pretty", "super", "just", "been",
            "going", "gonna", "fine", "good", "great", "okay", "ok", "nice", "cool", "weird",
            "crazy", "hard", "easy", "fun", "bad", "true", "false", "like", "about", "almost",
            "already", "still", "always", "never", "probably", "definitely", "actually", "literally",
            "basically", "honestly", "mostly", "only", "even", "too", "working", "broken", "busted",
            "done", "ready", "here", "there", "over", "up", "out", "off", "my", "your", "our",
            "their", "his", "her", "more", "less", "better", "worse", "best", "worst", "worth",
            "possible", "impossible", "important", "amazing", "awesome", "annoying", "confusing",
            "funny", "sad", "wild", "insane", "totally", "completely", "way", "getting", "looking",
            "feeling", "happening", "coming", "taking", "making", "being", "all",
        ],
    ),
    (
        "it's",
        "its",
        &[
            "own", "name", "size", "color", "height", "width", "value", "type", "state", "frame",
            "bounds", "center", "edge", "body", "head", "tail", "place", "position", "purpose",
            "role", "fault", "contents", "content", "data", "shape", "form", "power", "speed",
            "rate", "limit", "users",
        ],
    ),
    (
        "well",
        "we'll",
        &[
            "see", "be", "get", "go", "do", "have", "make", "take", "try", "find", "figure",
            "know", "talk", "meet", "check", "look", "fix", "build", "test", "send", "bring",
            "grab", "eat", "head", "leave", "start", "finish", "work", "play", "watch", "call",
            "text", "need", "want", "keep", "use", "probably", "definitely",
        ],
    ),
    (
        "hell",
        "he'll",
        &[
            "be", "get", "go", "do", "have", "make", "take", "try", "come", "know", "tell", "say",
            "ask", "see", "need", "want", "probably", "definitely", "never",
        ],
    ),
    (
        "shell",
        "she'll",
        &[
            "be", "get", "go", "do", "have", "make", "take", "try", "come", "know", "tell", "say",
            "ask", "see", "need", "want", "probably", "definitely", "never",
        ],
    ),
    (
        "id",
        "I'd",
        &[
            "like", "love", "rather", "prefer", "hate", "want", "need", "be", "have", "do", "say",
            "think", "guess", "bet", "hope", "wish", "imagine", "suggest", "recommend", "probably",
            "definitely", "honestly", "actually", "totally", "really", "never",
        ],
    ),
    (
        "ill",
        "I'll",
        &[
            "be", "get", "go", "do", "have", "make", "take", "try", "check", "look", "fix", "send",
            "bring", "grab", "come", "head", "leave", "start", "finish", "work", "call", "text",
            "tell", "ask", "see", "let", "give", "put", "keep", "use", "just", "probably",
            "definitely", "never",
        ],
    ),
    (
        "your",
        "you're",
        &[
            "welcome", "right", "wrong", "good", "fine", "great", "awesome", "amazing", "funny",
            "crazy", "wild", "not", "going", "gonna", "doing", "getting", "having", "making",
            "taking", "trying", "working", "looking", "coming", "leaving", "being", "so", "very",
            "really", "just", "still", "always", "never", "already", "almost", "about", "supposed",
            "able", "done", "ready", "here", "there", "the", "a", "an",
        ],
    ),
    (
        "you're",
        "your",
        &[
            "phone", "house", "home", "car", "dog", "cat", "friend", "friends", "family", "mom",
            "dad", "work", "job", "name", "place", "room", "way", "life", "time", "stuff",
            "things", "hands", "eyes", "head", "mind", "plan", "idea", "team", "app", "site",
            "code", "keyboard", "laptop", "computer", "mac", "iphone", "email", "message",
            "messages", "number", "address", "account", "password", "turn", "fault", "own",
        ],
    ),
    (
        "there",
        "they're",
        &[
            "going", "gonna", "not", "getting", "having", "doing", "trying", "making", "taking",
            "working", "looking", "waiting", "coming", "leaving", "playing", "watching", "eating",
            "talking", "thinking", "building", "fixing", "so", "very", "really", "both", "good",
            "fine", "ready", "done", "supposed", "able",
        ],
    ),
    (
        "there",
        "their",
        &[
            "own", "house", "home", "car", "dog", "cat", "friend", "friends", "family", "work",
            "job", "name", "place", "room", "way", "life", "time", "stuff", "things", "hands",
            "eyes", "head", "mind", "plan", "idea", "team", "app", "site", "code", "phone",
        ],
    ),
    (
        "their",
        "there",
        &["is", "are", "was", "were", "will", "would", "should", "could", "might", "may", "has"],
    ),
    (
        "to",
        "too",
        &[
            "much", "many", "bad", "big", "small", "tall", "short", "fast", "slow", "hard", "easy",
            "late", "early", "hot", "cold", "loud", "quiet", "far", "high", "low", "long", "wide",
            "heavy", "light", "bright", "dark", "crazy", "weird", "tired", "busy", "hungry",
            "sick", "old", "young", "soon", "close", "expensive", "cheap", "noisy", "slowly",
        ],
    ),
];

/// Preceding-word disambiguation rules where `prev_word` determines `curr_word`
/// (e.g. `more then` -> `more than`, `better then` -> `better than`).
const PREV_COMPARATIVES: &[&str] = &[
    "more", "less", "better", "worse", "faster", "slower", "bigger", "smaller", "higher", "lower",
    "longer", "shorter", "older", "newer", "earlier", "later", "rather", "other", "wider",
    "taller", "closer", "further", "farther", "harder", "easier", "stronger", "weaker", "nicer",
];

/// Given a just-committed `(prev_word, curr_word)` pair, returns `Some(replacement_prev)`
/// if `curr_word` unambiguously disambiguates `prev_word` (preserving initial capitalization!).
pub fn retroactive_prev_fix(prev_word: &str, curr_word: &str) -> Option<String> {
    let prev_low = prev_word.to_ascii_lowercase();
    let curr_low = curr_word.to_ascii_lowercase();

    for &(from, to, followers) in RETRO_NEXT_RULES {
        if prev_low == from && followers.contains(&curr_low.as_str()) {
            return Some(preserve_initial_case(prev_word, to));
        }
    }
    None
}

/// Checks if `prev_word` disambiguates `curr_word` (e.g. `more then` -> `than`).
pub fn contextual_curr_fix(prev_word: Option<&str>, curr_word: &str) -> Option<String> {
    let prev = prev_word?.to_ascii_lowercase();
    let curr_low = curr_word.to_ascii_lowercase();
    if curr_low == "then" && PREV_COMPARATIVES.contains(&prev.as_str()) {
        return Some(preserve_initial_case(curr_word, "than"));
    }
    None
}

/// Extra joint contextual bonus when scoring a 2-word beam `(h1, h2)` at a word boundary.
pub fn beam_pair_bonus(h1_lower: &str, h2_lower: &str) -> f32 {
    for &(_from, to, followers) in RETRO_NEXT_RULES {
        if h1_lower.eq_ignore_ascii_case(to) && followers.contains(&h2_lower) {
            return 2.4;
        }
    }
    if h2_lower == "than" && PREV_COMPARATIVES.contains(&h1_lower) {
        return 2.2;
    }
    0.0
}

fn preserve_initial_case(orig: &str, target: &str) -> String {
    if target.starts_with("I'") {
        return target.to_string();
    }
    let orig_first_upper = orig.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    let orig_all_upper = orig.len() > 1 && orig.chars().all(|c| !c.is_ascii_alphabetic() || c.is_ascii_uppercase());
    if orig_all_upper {
        target.to_ascii_uppercase()
    } else if orig_first_upper {
        let mut chars = target.chars();
        match chars.next() {
            Some(c) => format!("{}{}", c.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        }
    } else {
        target.to_string()
    }
}
