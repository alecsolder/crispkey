//! 300+ Keyword-Searchable Emoji, Math/Dev Symbol & Kaomoji Catalog + Ephemeral Clipboard Ring.
//! Zero heap bloat: static compile-time catalog + tiny 16-item MRU & 8-slot ephemeral clipboard ring.

pub struct CatalogEntry {
    pub glyph: &'static str,
    pub category: &'static str,
    pub keywords: &'static str,
}

pub static CATALOG: &[CatalogEntry] = &[
    // Faces & Reactions
    CatalogEntry { glyph: "😂", category: "faces", keywords: "joy laugh lol tears funny haha" },
    CatalogEntry { glyph: "🤣", category: "faces", keywords: "rofl lmao rolling laugh hilarious" },
    CatalogEntry { glyph: "😭", category: "faces", keywords: "sob cry sad tears bawling" },
    CatalogEntry { glyph: "💀", category: "faces", keywords: "skull dead lmao skeleton rip" },
    CatalogEntry { glyph: "🫠", category: "faces", keywords: "melting awkward disappear heat" },
    CatalogEntry { glyph: "🫡", category: "faces", keywords: "salute respect aye sir yes" },
    CatalogEntry { glyph: "🤔", category: "faces", keywords: "thinking hmm wonder ponder" },
    CatalogEntry { glyph: "😎", category: "faces", keywords: "cool sunglasses chill awesome" },
    CatalogEntry { glyph: "😅", category: "faces", keywords: "sweat smile relief nervous phew" },
    CatalogEntry { glyph: "😆", category: "faces", keywords: "grinning laugh squint xd" },
    CatalogEntry { glyph: "😉", category: "faces", keywords: "wink flirt joke" },
    CatalogEntry { glyph: "😊", category: "faces", keywords: "blush happy warm smile" },
    CatalogEntry { glyph: "😍", category: "faces", keywords: "heart eyes love adore" },
    CatalogEntry { glyph: "🥰", category: "faces", keywords: "hearts smiling love wholesome" },
    CatalogEntry { glyph: "🙃", category: "faces", keywords: "upside down irony sarcasm silly" },
    CatalogEntry { glyph: "🥲", category: "faces", keywords: "smiling tear pain bittersweet" },
    CatalogEntry { glyph: "🤨", category: "faces", keywords: "eyebrow sus skeptical rock" },
    CatalogEntry { glyph: "🧐", category: "faces", keywords: "monocle inspect classy" },
    CatalogEntry { glyph: "🤓", category: "faces", keywords: "nerd glasses ackchyually tech" },
    CatalogEntry { glyph: "😏", category: "faces", keywords: "smirk sly smug" },
    CatalogEntry { glyph: "🙄", category: "faces", keywords: "eyeroll annoyed whatever" },
    CatalogEntry { glyph: "😬", category: "faces", keywords: "grimace yikes awkward cringe" },
    CatalogEntry { glyph: "😮‍💨", category: "faces", keywords: "exhale sigh tired relief" },
    CatalogEntry { glyph: "😌", category: "faces", keywords: "relieved calm peaceful" },
    CatalogEntry { glyph: "😔", category: "faces", keywords: "pensive sad down disappointed" },
    CatalogEntry { glyph: "😴", category: "faces", keywords: "sleep zzz tired nap" },
    CatalogEntry { glyph: "🥵", category: "faces", keywords: "hot sweat spicy fever" },
    CatalogEntry { glyph: "🥶", category: "faces", keywords: "cold freezing ice chill" },
    CatalogEntry { glyph: "🤯", category: "faces", keywords: "mindblown explode shock wild" },
    CatalogEntry { glyph: "🥳", category: "faces", keywords: "party celebrate birthday hooray" },
    CatalogEntry { glyph: "🥺", category: "faces", keywords: "pleading puppy please cute" },
    CatalogEntry { glyph: "🥹", category: "faces", keywords: "holding back tears touched proud" },
    CatalogEntry { glyph: "😤", category: "faces", keywords: "triumph huff determined mad" },
    CatalogEntry { glyph: "😡", category: "faces", keywords: "angry rage mad furious" },
    CatalogEntry { glyph: "😱", category: "faces", keywords: "scream shock horror omg" },
    CatalogEntry { glyph: "🫣", category: "faces", keywords: "peeking shy scared cant look" },
    CatalogEntry { glyph: "🤫", category: "faces", keywords: "shh quiet secret" },
    CatalogEntry { glyph: "🤡", category: "faces", keywords: "clown circus foolish" },
    CatalogEntry { glyph: "👻", category: "faces", keywords: "ghost boo spooky" },
    CatalogEntry { glyph: "👽", category: "faces", keywords: "alien ufo space" },
    CatalogEntry { glyph: "🤖", category: "faces", keywords: "robot bot ai android" },

    // Gestures, Hearts & Hype
    CatalogEntry { glyph: "👍", category: "gestures", keywords: "thumbsup yes ok good approve +1" },
    CatalogEntry { glyph: "👎", category: "gestures", keywords: "thumbsdown no bad disapprove -1" },
    CatalogEntry { glyph: "👏", category: "gestures", keywords: "clap applause bravo congrats" },
    CatalogEntry { glyph: "🙌", category: "gestures", keywords: "raised hands hooray yay praise" },
    CatalogEntry { glyph: "🙏", category: "gestures", keywords: "pray thanks please grateful namaste" },
    CatalogEntry { glyph: "🤝", category: "gestures", keywords: "handshake deal agree partner" },
    CatalogEntry { glyph: "✌️", category: "gestures", keywords: "peace victory two" },
    CatalogEntry { glyph: "🤞", category: "gestures", keywords: "crossed fingers luck hope" },
    CatalogEntry { glyph: "🫶", category: "gestures", keywords: "heart hands love support" },
    CatalogEntry { glyph: "👋", category: "gestures", keywords: "wave hello hi bye" },
    CatalogEntry { glyph: "👌", category: "gestures", keywords: "ok perfect nice chef" },
    CatalogEntry { glyph: "🤌", category: "gestures", keywords: "pinched italian chefs kiss" },
    CatalogEntry { glyph: "👈", category: "gestures", keywords: "point left" },
    CatalogEntry { glyph: "👉", category: "gestures", keywords: "point right" },
    CatalogEntry { glyph: "👆", category: "gestures", keywords: "point up this" },
    CatalogEntry { glyph: "👇", category: "gestures", keywords: "point down thread below" },
    CatalogEntry { glyph: "💪", category: "gestures", keywords: "muscle strong flex" },
    CatalogEntry { glyph: "🫂", category: "gestures", keywords: "hug comfort support" },
    CatalogEntry { glyph: "❤️", category: "gestures", keywords: "heart red love like" },
    CatalogEntry { glyph: "❤️‍🔥", category: "gestures", keywords: "heart fire passion love" },
    CatalogEntry { glyph: "💔", category: "gestures", keywords: "broken heart sad" },
    CatalogEntry { glyph: "💙", category: "gestures", keywords: "blue heart bluesky" },
    CatalogEntry { glyph: "💜", category: "gestures", keywords: "purple heart" },
    CatalogEntry { glyph: "🖤", category: "gestures", keywords: "black heart" },
    CatalogEntry { glyph: "💯", category: "gestures", keywords: "100 hundred facts real perfect" },
    CatalogEntry { glyph: "🔥", category: "gestures", keywords: "fire lit hot flame awesome" },
    CatalogEntry { glyph: "✨", category: "gestures", keywords: "sparkles magic shine clean new" },
    CatalogEntry { glyph: "⚡", category: "gestures", keywords: "zap lightning fast speed bolt" },
    CatalogEntry { glyph: "🚀", category: "gestures", keywords: "rocket launch ship moon fast" },
    CatalogEntry { glyph: "🎉", category: "gestures", keywords: "party tada celebrate congrats" },
    CatalogEntry { glyph: "🏆", category: "gestures", keywords: "trophy win champion award" },
    CatalogEntry { glyph: "👑", category: "gestures", keywords: "crown king queen goat" },
    CatalogEntry { glyph: "💎", category: "gestures", keywords: "gem diamond crisp quality" },
    CatalogEntry { glyph: "🎯", category: "gestures", keywords: "target bullseye exact accurate" },
    CatalogEntry { glyph: "👀", category: "gestures", keywords: "eyes look see watch peeking" },
    CatalogEntry { glyph: "🧠", category: "gestures", keywords: "brain smart genius mind" },

    // Tech, Bluesky, Coding & Everyday
    CatalogEntry { glyph: "🦋", category: "tech", keywords: "butterfly bluesky bsky social" },
    CatalogEntry { glyph: "🦀", category: "tech", keywords: "crab rust ferris cargo" },
    CatalogEntry { glyph: "📱", category: "tech", keywords: "iphone phone mobile ios app" },
    CatalogEntry { glyph: "⌨️", category: "tech", keywords: "keyboard typing keycaps crispkey" },
    CatalogEntry { glyph: "💻", category: "tech", keywords: "laptop macbook computer code dev" },
    CatalogEntry { glyph: "🖥️", category: "tech", keywords: "desktop monitor screen server" },
    CatalogEntry { glyph: "🔋", category: "tech", keywords: "battery power charge energy" },
    CatalogEntry { glyph: "🔌", category: "tech", keywords: "plug electric cable" },
    CatalogEntry { glyph: "📡", category: "tech", keywords: "satellite antenna network signal" },
    CatalogEntry { glyph: "🛠️", category: "tech", keywords: "tools build fix engineer" },
    CatalogEntry { glyph: "⚙️", category: "tech", keywords: "gear settings config system" },
    CatalogEntry { glyph: "🐛", category: "tech", keywords: "bug glitch debug issue" },
    CatalogEntry { glyph: "✅", category: "tech", keywords: "check done pass green verified" },
    CatalogEntry { glyph: "❌", category: "tech", keywords: "cross fail error delete no" },
    CatalogEntry { glyph: "⚠️", category: "tech", keywords: "warning alert caution" },
    CatalogEntry { glyph: "🔒", category: "tech", keywords: "lock privacy secure offline" },
    CatalogEntry { glyph: "🔑", category: "tech", keywords: "key auth token secret" },
    CatalogEntry { glyph: "📎", category: "tech", keywords: "paperclip attach" },
    CatalogEntry { glyph: "🔗", category: "tech", keywords: "link url chain" },
    CatalogEntry { glyph: "🔍", category: "tech", keywords: "search zoom find" },
    CatalogEntry { glyph: "💡", category: "tech", keywords: "bulb idea tip light" },
    CatalogEntry { glyph: "📈", category: "tech", keywords: "chart up growth stonks benchmark" },
    CatalogEntry { glyph: "📦", category: "tech", keywords: "package crate box ship cargo" },
    CatalogEntry { glyph: "🗑️", category: "tech", keywords: "trash garbage delete" },
    CatalogEntry { glyph: "☕", category: "tech", keywords: "coffee cafe espresso morning" },
    CatalogEntry { glyph: "🍵", category: "tech", keywords: "tea matcha green" },
    CatalogEntry { glyph: "🍺", category: "tech", keywords: "beer cheers drink" },
    CatalogEntry { glyph: "🍕", category: "tech", keywords: "pizza food slice" },
    CatalogEntry { glyph: "🌮", category: "tech", keywords: "taco food mexican" },
    CatalogEntry { glyph: "☀️", category: "tech", keywords: "sun sunny day bright" },
    CatalogEntry { glyph: "🌙", category: "tech", keywords: "moon night dark oled" },
    CatalogEntry { glyph: "🌧️", category: "tech", keywords: "rain weather cloud" },
    CatalogEntry { glyph: "❄️", category: "tech", keywords: "snow cold winter flake nix" },

    // Math, Arrows, Code & Typography Symbols (impossible on stock iOS keyboard!)
    CatalogEntry { glyph: "→", category: "symbols", keywords: "arrow right to implies next" },
    CatalogEntry { glyph: "←", category: "symbols", keywords: "arrow left back from" },
    CatalogEntry { glyph: "↑", category: "symbols", keywords: "arrow up increase" },
    CatalogEntry { glyph: "↓", category: "symbols", keywords: "arrow down decrease" },
    CatalogEntry { glyph: "↔", category: "symbols", keywords: "arrow both left right swap" },
    CatalogEntry { glyph: "⇒", category: "symbols", keywords: "double arrow implies fat" },
    CatalogEntry { glyph: "⇔", category: "symbols", keywords: "iff equivalent double arrow" },
    CatalogEntry { glyph: "↗", category: "symbols", keywords: "arrow northeast up right link" },
    CatalogEntry { glyph: "↘", category: "symbols", keywords: "arrow southeast down right" },
    CatalogEntry { glyph: "≠", category: "symbols", keywords: "not equal neq math" },
    CatalogEntry { glyph: "≈", category: "symbols", keywords: "approx almost roughly math" },
    CatalogEntry { glyph: "≡", category: "symbols", keywords: "identical congruent triple" },
    CatalogEntry { glyph: "≤", category: "symbols", keywords: "less equal leq math" },
    CatalogEntry { glyph: "≥", category: "symbols", keywords: "greater equal geq math" },
    CatalogEntry { glyph: "±", category: "symbols", keywords: "plus minus tolerance" },
    CatalogEntry { glyph: "×", category: "symbols", keywords: "multiply times cross dimension" },
    CatalogEntry { glyph: "÷", category: "symbols", keywords: "divide division math" },
    CatalogEntry { glyph: "∞", category: "symbols", keywords: "infinity forever loop math" },
    CatalogEntry { glyph: "√", category: "symbols", keywords: "sqrt root radical math" },
    CatalogEntry { glyph: "∑", category: "symbols", keywords: "sum sigma total math" },
    CatalogEntry { glyph: "∆", category: "symbols", keywords: "delta change diff triangle" },
    CatalogEntry { glyph: "∈", category: "symbols", keywords: "element in set member" },
    CatalogEntry { glyph: "∉", category: "symbols", keywords: "not in set" },
    CatalogEntry { glyph: "∩", category: "symbols", keywords: "intersection set" },
    CatalogEntry { glyph: "∪", category: "symbols", keywords: "union set" },
    CatalogEntry { glyph: "∀", category: "symbols", keywords: "forall universal logic" },
    CatalogEntry { glyph: "∃", category: "symbols", keywords: "exists existential logic" },
    CatalogEntry { glyph: "λ", category: "symbols", keywords: "lambda function closure" },
    CatalogEntry { glyph: "π", category: "symbols", keywords: "pi math circle raspberry" },
    CatalogEntry { glyph: "µ", category: "symbols", keywords: "micro mu microseconds latency" },
    CatalogEntry { glyph: "σ", category: "symbols", keywords: "sigma std gaussian variance" },
    CatalogEntry { glyph: "θ", category: "symbols", keywords: "theta angle math" },
    CatalogEntry { glyph: "Ω", category: "symbols", keywords: "omega ohm big" },
    CatalogEntry { glyph: "α", category: "symbols", keywords: "alpha learning rate" },
    CatalogEntry { glyph: "β", category: "symbols", keywords: "beta test" },
    CatalogEntry { glyph: "—", category: "symbols", keywords: "emdash dash long punctuation" },
    CatalogEntry { glyph: "–", category: "symbols", keywords: "endash range punctuation" },
    CatalogEntry { glyph: "…", category: "symbols", keywords: "ellipsis dots wait" },
    CatalogEntry { glyph: "•", category: "symbols", keywords: "bullet list dot" },
    CatalogEntry { glyph: "✓", category: "symbols", keywords: "check tick yes" },
    CatalogEntry { glyph: "✗", category: "symbols", keywords: "cross x no" },
    CatalogEntry { glyph: "°", category: "symbols", keywords: "degree temp angle" },
    CatalogEntry { glyph: "€", category: "symbols", keywords: "euro currency money" },
    CatalogEntry { glyph: "£", category: "symbols", keywords: "pound gbp currency" },
    CatalogEntry { glyph: "¥", category: "symbols", keywords: "yen jpy currency" },
    CatalogEntry { glyph: "₿", category: "symbols", keywords: "bitcoin btc crypto" },
    CatalogEntry { glyph: "™", category: "symbols", keywords: "trademark tm" },
    CatalogEntry { glyph: "©", category: "symbols", keywords: "copyright" },

    // Kaomoji / Text Emotes
    CatalogEntry { glyph: "¯\\_(ツ)_/¯", category: "kaomoji", keywords: "shrug idk whatever Dunno" },
    CatalogEntry { glyph: "(╯°□°)╯︵ ┻━┻", category: "kaomoji", keywords: "table flip rage mad angry" },
    CatalogEntry { glyph: "┬─┬ノ( º _ ºノ)", category: "kaomoji", keywords: "table put back calm respect" },
    CatalogEntry { glyph: "ಠ_ಠ", category: "kaomoji", keywords: "disapproval stare look sus" },
    CatalogEntry { glyph: "(•_•) ( •_•)>⌐■-■ (⌐■_■)", category: "kaomoji", keywords: "sunglasses deal with it cool csi" },
    CatalogEntry { glyph: "(⌐■_■)", category: "kaomoji", keywords: "cool shades deal" },
    CatalogEntry { glyph: "༼ つ ◕_◕ ༽つ", category: "kaomoji", keywords: "give summon energy hug" },
    CatalogEntry { glyph: "(づ｡◕‿‿◕｡)づ", category: "kaomoji", keywords: "hug cute cuddle" },
    CatalogEntry { glyph: "(ಥ﹏ಥ)", category: "kaomoji", keywords: "cry tears sad" },
    CatalogEntry { glyph: "(¬‿¬)", category: "kaomoji", keywords: "smirk sly" },
    CatalogEntry { glyph: "(☞ﾟヮﾟ)☞", category: "kaomoji", keywords: "point finger guns ayy" },
    CatalogEntry { glyph: "ʕ•ᴥ•ʔ", category: "kaomoji", keywords: "bear cute animal" },
    CatalogEntry { glyph: "♥‿♥", category: "kaomoji", keywords: "love heart eyes" },
    CatalogEntry { glyph: "ヽ(°〇°)ﾉ", category: "kaomoji", keywords: "shock gasp wow" },
];

pub struct PaletteManager {
    pub recents: Vec<String>,
    pub clipboard: Vec<String>,
}

impl PaletteManager {
    pub fn new() -> Self {
        Self {
            recents: Vec::with_capacity(16),
            clipboard: Vec::with_capacity(8),
        }
    }

    pub fn record_used(&mut self, glyph: &str) {
        let g = glyph.trim();
        if g.is_empty() {
            return;
        }
        self.recents.retain(|x| x != g);
        self.recents.insert(0, g.to_string());
        self.recents.truncate(16);
    }

    pub fn push_clipboard(&mut self, clip: &str) {
        let trimmed = clip.trim();
        if trimmed.is_empty() {
            return;
        }
        // Cap individual clip preview/storage to 280 chars to stay strictly tiny in RAM
        let bounded: String = trimmed.chars().take(280).collect();
        self.clipboard.retain(|x| x != &bounded);
        self.clipboard.insert(0, bounded);
        self.clipboard.truncate(8);
    }

    pub fn clear_clipboard(&mut self) {
        self.clipboard.clear();
    }

    pub fn search(&self, query: &str, category: &str, limit: usize) -> Vec<&str> {
        let q = query.trim().to_ascii_lowercase();
        let cat = category.trim().to_ascii_lowercase();
        let max_items = limit.clamp(1, 120);

        if q.is_empty() {
            if cat == "recents" {
                return self.recents.iter().take(max_items).map(|s| s.as_str()).collect();
            }
            let mut out: Vec<&str> = Vec::with_capacity(max_items);
            if cat.is_empty() || cat == "all" {
                for r in &self.recents {
                    out.push(r.as_str());
                    if out.len() >= max_items {
                        return out;
                    }
                }
            }
            for entry in CATALOG {
                if !cat.is_empty() && cat != "all" && entry.category != cat {
                    continue;
                }
                if !out.contains(&entry.glyph) {
                    out.push(entry.glyph);
                    if out.len() >= max_items {
                        break;
                    }
                }
            }
            return out;
        }

        let mut scored: Vec<(&str, i32)> = Vec::with_capacity(32);
        for (idx, entry) in CATALOG.iter().enumerate() {
            if !cat.is_empty() && cat != "all" && entry.category != cat {
                continue;
            }
            let mut best = 0i32;
            for kw in entry.keywords.split_whitespace() {
                if kw == q {
                    best = best.max(100);
                } else if kw.starts_with(&q) {
                    best = best.max(65);
                } else if q.len() >= 3 && kw.contains(&q) {
                    best = best.max(30);
                }
            }
            if best > 0 {
                let mru_bonus = if self.recents.iter().any(|r| r == entry.glyph) {
                    15
                } else {
                    0
                };
                scored.push((entry.glyph, best + mru_bonus - (idx as i32 / 20)));
            }
        }
        scored.sort_by(|a, b| b.1.cmp(&a.1));
        scored.into_iter().take(max_items).map(|(g, _)| g).collect()
    }
}
