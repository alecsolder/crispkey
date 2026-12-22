//! Smart Context Analyzer for Bluesky `@handle.bsky.social`, `#hashtags`, URLs, emails, and code tokens.
//! Prevents unwanted autocorrect or auto-capitalization mid-handle/URL.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypingContextMode {
    NormalProse,
    /// Typing `@alice.bsky.social`, `#rustlang`, `https://...`, `foo@bar.com`, `snake_case`, etc.
    StructuredLiteral,
}

pub struct ContextGuard;

impl ContextGuard {
    /// Inspects recent committed tail + active word to decide if autocorrect should stand down.
    pub fn classify(context_tail: &str, active_raw: &str) -> TypingContextMode {
        // Explicit `::query` or `:shortcode:` emoji search always runs through the decoder!
        if active_raw.starts_with(':') {
            return TypingContextMode::NormalProse;
        }
        // Check the contiguous non-whitespace token ending at the cursor
        let current_full_token = context_tail
            .rsplit(|c: char| c.is_whitespace())
            .next()
            .unwrap_or(active_raw);

        if current_full_token.starts_with('@')
            || current_full_token.starts_with('#')
            || current_full_token.starts_with('/')
            || current_full_token.contains("://")
            || current_full_token.contains("www.")
            || current_full_token.contains('_')
            || (current_full_token.contains('.') && current_full_token.len() > 1)
            || (current_full_token.contains('@') && current_full_token.len() > 1)
        {
            return TypingContextMode::StructuredLiteral;
        }

        // Also detect camelCase / PascalCase code identifiers (e.g. `UIInputView`, `useState`)
        if active_raw.len() >= 3 && active_raw.chars().skip(1).any(|c| c.is_ascii_uppercase()) {
            return TypingContextMode::StructuredLiteral;
        }

        TypingContextMode::NormalProse
    }
}
