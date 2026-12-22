#!/usr/bin/env python3
"""
Compiles rust-core/src/dict_data.rs + exact v2.0 Rust algorithms (10,300+ morphological words,
26x26 Banded-DTW Corner-Anchor Swipe Decoder, 2D Gaussian Tap Beam Search, Bluesky Context Guard,
Emoji Shortcodes, Custom Snippets, One-Handed Docking) into web-testbed/crispkey_local_engine.js.
"""
import json
import pathlib
import re

dict_rs = pathlib.Path("/home/pi/.gemini/antigravity-cli/scratch/crispkey/rust-core/src/dict_data.rs").read_text()

def grab_str(name):
    m = re.search(rf'pub static {name}: &str = "([^"]*)";', dict_rs)
    return m.group(1) if m else ""

def grab_pairs(name):
    block = dict_rs.split(f"{name}: &[(&str, &str)] = &[")[1].split("];")[0]
    return re.findall(r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)', block)

bigrams_block = dict_rs.split("BIGRAMS: &[(&str, &str, f32)] = &[")[1].split("];")[0]
bigrams = [(a, b, float(c)) for a, b, c in re.findall(r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*([0-9.]+)\s*\)', bigrams_block)]

stems = {k: grab_str(k) for k in [
    "PLAIN_WORDS", "VERBS_PLAIN", "VERBS_SILENT_E", "VERBS_SIBILANT", "VERBS_Y",
    "VERBS_DOUBLE", "NOUNS_PLAIN", "NOUNS_Y", "NOUNS_ES", "ADJ_GRAD", "ADJ_E", "ADJ_Y", "ADJ_LY",
    "EXTRA_NOUNS_20K", "NESS_LESS_FUL_ROOTS"
]}

prefix_block = dict_rs.split("PREFIX_FAMILIES: &[(&str, &str)] = &[")[1].split("];")[0]
prefix_families = re.findall(r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)', prefix_block)

trigrams_block = dict_rs.split("TRIGRAMS: &[(&str, &str, &str)] = &[")[1].split("];")[0]
trigrams = re.findall(r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)', trigrams_block)

contractions = grab_pairs("CONTRACTIONS_AND_CASING")
emoji_shortcodes = [(k, v.replace("\\\\", "\\")) for k, v in grab_pairs("EMOJI_SHORTCODES")]
word_emoji_hints = grab_pairs("WORD_EMOJI_HINTS")
default_snippets = [(k, v.replace("\\\\", "\\")) for k, v in grab_pairs("DEFAULT_SNIPPETS")]

emoji_cat_rs = pathlib.Path("/home/pi/.gemini/antigravity-cli/scratch/crispkey/rust-core/src/emoji_catalog.rs").read_text()
catalog_items = [
    {"glyph": g.replace("\\\\", "\\"), "category": c, "keywords": kw}
    for g, c, kw in re.findall(r'CatalogEntry\s*\{\s*glyph:\s*"([^"]+)",\s*category:\s*"([^"]+)",\s*keywords:\s*"([^"]+)"\s*\}', emoji_cat_rs)
]

js = f"""// Auto-generated CrispKey v3.0 1:1 Spatial + DTW Swipe + Palette Engine (synced from rust-core)
(function(global) {{
  const STEMS = {json.dumps(stems)};
  const PREFIX_FAMILIES = {json.dumps(prefix_families)};
  const CONTRACTIONS = {json.dumps(contractions)};
  const BIGRAMS = {json.dumps(bigrams)};
  const TRIGRAMS = {json.dumps(trigrams)};
  const EMOJI_SHORTCODES = {json.dumps(emoji_shortcodes)};
  const WORD_EMOJI_HINTS = {json.dumps(word_emoji_hints)};
  const DEFAULT_SNIPPETS = {json.dumps(default_snippets)};
  const CATALOG = {json.dumps(catalog_items)};

  const N_RESAMPLE = 24;
  const DTW_BAND = 3;

  class TrieNode {{
    constructor() {{
      this.children = new Int32Array(26);
      this.wordId = -1;
      this.bestCompId = -1;
      this.maxSubtree = -Infinity;
    }}
  }}

  class LocalCrispEngine {{
    constructor(showNumberRow = false) {{
      this.showNumberRow = !!showNumberRow;
      this.symbolsMode = false;
      this.oneHanded = 0; // 0=Full, 1=Left, 2=Right
      this.shift = "shift";
      this.autocorrect = true;
      this.swipeEnabled = true;
      this.sigmaX = 0.044;
      this.sigmaY = 0.068;
      this.keys = [];

      this.nodes = [new TrieNode()];
      this.words = [];
      this.wordLookup = new Map();
      this.swipeBuckets = Array.from({{ length: 26 * 26 }}, () => []);
      this.bigramMap = new Map();
      for (const [p, n, b] of BIGRAMS) this.bigramMap.set(p + " " + n, b);
      this.emojiShortMap = new Map(EMOJI_SHORTCODES);
      this.wordEmojiMap = new Map(WORD_EMOJI_HINTS);
      this.snippets = new Map(DEFAULT_SNIPPETS.map(([k, v]) => [k.toLowerCase(), v]));

      const defaultDisp = new Map(CONTRACTIONS);
      let rank = 0;
      const add = (w, pen = 0) => {{
        const lf = -0.34 * Math.log(rank + 1.0) - pen;
        rank++;
        this.insertWord(w, defaultDisp.get(w) || w, lf, false);
      }};

      for (const w of STEMS.PLAIN_WORDS.split(/\\s+/)) if (w) add(w, 0);
      for (const v of STEMS.VERBS_PLAIN.split(/\\s+/)) if (v) {{
        add(v, 0); add(v + "s", 0.18); add(v + "ed", 0.16); add(v + "ing", 0.14); add(v + "er", 0.42);
      }}
      for (const v of STEMS.VERBS_SILENT_E.split(/\\s+/)) if (v) {{
        const st = v.slice(0, -1);
        add(v, 0); add(v + "s", 0.18); add(v + "d", 0.16); add(st + "ing", 0.14); add(v + "r", 0.42);
      }}
      for (const v of STEMS.VERBS_SIBILANT.split(/\\s+/)) if (v) {{
        add(v, 0); add(v + "es", 0.20); add(v + "ed", 0.18); add(v + "ing", 0.15);
      }}
      for (const v of STEMS.VERBS_Y.split(/\\s+/)) if (v) {{
        const st = v.slice(0, -1);
        add(v, 0); add(st + "ies", 0.20); add(st + "ied", 0.18); add(v + "ing", 0.15);
      }}
      for (const v of STEMS.VERBS_DOUBLE.split(/\\s+/)) if (v) {{
        const c = v.slice(-1);
        add(v, 0); add(v + "s", 0.18); add(v + c + "ed", 0.18); add(v + c + "ing", 0.15);
      }}
      for (const n of STEMS.NOUNS_PLAIN.split(/\\s+/)) if (n) {{ add(n, 0.05); add(n + "s", 0.20); }}
      for (const n of STEMS.NOUNS_Y.split(/\\s+/)) if (n) {{ add(n, 0.05); add(n.slice(0, -1) + "ies", 0.22); }}
      for (const n of STEMS.NOUNS_ES.split(/\\s+/)) if (n) {{ add(n, 0.05); add(n + "es", 0.22); }}
      for (const a of STEMS.ADJ_GRAD.split(/\\s+/)) if (a) {{
        add(a, 0.05); add(a + "er", 0.30); add(a + "est", 0.36); add(a + "ly", 0.20); add(a + "ness", 0.48);
      }}
      for (const a of STEMS.ADJ_E.split(/\\s+/)) if (a) {{
        add(a, 0.05); add(a + "r", 0.30); add(a + "st", 0.36); add(a + "ly", 0.20); add(a + "ness", 0.48);
      }}
      for (const a of STEMS.ADJ_Y.split(/\\s+/)) if (a) {{
        const st = a.slice(0, -1);
        add(a, 0.05); add(st + "ier", 0.32); add(st + "iest", 0.38); add(st + "ily", 0.26); add(st + "iness", 0.50);
      }}
      for (const a of STEMS.ADJ_LY.split(/\\s+/)) if (a) {{ add(a, 0.08); add(a + "ly", 0.18); }}
      for (const n of STEMS.EXTRA_NOUNS_20K.split(/\\s+/)) if (n) {{ add(n, 0.14); add(n + "s", 0.28); }}
      const skipFul = new Set(["home","wire","seam","effort","spot","flaw","end","count","breath","cloud","star","sun","moon","wind","rain","snow","bone","blood","sweat","word"]);
      for (const b of STEMS.NESS_LESS_FUL_ROOTS.split(/\\s+/)) if (b) {{
        add(b + "less", 0.24); add(b + "lessly", 0.38); add(b + "lessness", 0.52);
        if (!skipFul.has(b)) {{ add(b + "ful", 0.22); add(b + "fully", 0.32); add(b + "fulness", 0.50); }}
      }}
      for (const [pref, bases] of PREFIX_FAMILIES) {{
        for (const b of bases.split(/\\s+/)) if (b) {{
          const pb = pref + b;
          add(pb, 0.20);
          if (!/(s|ed|en|ing|ly|able|ness|ion|ment)$/.test(pb)) {{
            add(pb + "s", 0.32);
            if (pb.endsWith("e")) {{ add(pb + "d", 0.32); add(pb.slice(0, -1) + "ing", 0.30); }}
            else {{ add(pb + "ed", 0.32); add(pb + "ing", 0.30); }}
          }}
        }}
      }}
      for (const [k, v] of CONTRACTIONS) this.insertWord(k, v, -0.42, false);

      for (const b of this.swipeBuckets) {{
        b.sort((x, y) => this.words[y].logFreq - this.words[x].logFreq);
      }}

      this.personalBigrams = [];
      this.paletteRecents = [];
      this.clipboardRing = [];
      this.undoStack = [];
      this.redoStack = [];
      this.calibOffsets = Array.from({{ length: 26 }}, () => [0, 0]);
      this.calibCounts = new Uint32Array(26);
      this.calibEnabled = true;
      this.showingNextPreds = false;
      this.prev2WordLower = null;
      this.activeRaw = "";
      this.activeTaps = [];
      this.activeInitShift = true;
      this.activeAllCaps = false;
      this.candidates = [];
      this.prevWordLower = null;
      this.contextTail = "";
      this.lastUndo = null;
      this.justSwiped = null;
      this.lastSpaceMs = 0;
      this.lastShiftMs = 0;
      this.trackpadAccum = 0;
      this.rebuildLayout();
      this.populateNextWords();
    }}

    recordPersonalTransition(prev, nextDisp) {{
      if (!prev || !nextDisp) return;
      const clean = nextDisp.trim();
      if (!clean || clean.length > 28) return;
      const found = this.personalBigrams.find((b) => b.p === prev && b.n.toLowerCase() === clean.toLowerCase());
      if (found) {{ found.c++; found.n = clean; return; }}
      if (this.personalBigrams.length >= 512) {{
        const idx = this.personalBigrams.findIndex((b) => b.c <= 1);
        if (idx >= 0) this.personalBigrams.splice(idx, 1); else return;
      }}
      this.personalBigrams.push({{ p: prev, n: clean, c: 1 }});
    }}

    personalBoost(prev, candLow) {{
      if (!prev) return 0;
      const f = this.personalBigrams.find((b) => b.p === prev && b.n.toLowerCase() === candLow);
      return f ? Math.min(3.2, 0.95 + Math.log(f.c) * 0.85) : 0;
    }}

    exportPersonalLM() {{
      return this.personalBigrams.map((b) => `${{b.p}}\\t${{b.n}}\\t${{b.c}}`).join("\\n");
    }}

    importPersonalLM(tsv) {{
      if (!tsv) return;
      for (const ln of tsv.split("\\n")) {{
        const [p, n, cs] = ln.split("\\t");
        const c = parseInt(cs, 10);
        if (p && n && c > 0 && this.personalBigrams.length < 512) this.personalBigrams.push({{ p, n, c }});
      }}
      if (!this.activeRaw && !this.justSwiped) this.populateNextWords();
    }}

    populateNextWords() {{
      if (this.activeRaw || this.justSwiped) return;
      if (!this.contextTail.endsWith(" ") && this.isStructuredLiteralContext()) {{
        this.candidates = []; this.showingNextPreds = false; return;
      }}
      const t = this.contextTail.replace(/ +$/, "");
      const sentStart = this.shift !== "lower" && (!this.contextTail || /[.!?\\n]$/.test(t));
      if (sentStart || !this.prevWordLower) {{
        this.candidates = ["I", "The", "Hey"].map((x) => ({{ text: x, score: 1, isLiteral: false, autoOk: false }}));
        this.showingNextPreds = true;
        return;
      }}
      const p1 = this.prevWordLower;
      const scored = [];
      for (const b of this.personalBigrams) {{
        if (b.p === p1) scored.push([b.n, 3.0 + b.c * 0.75]);
      }}
      if (this.prev2WordLower) {{
        for (const [t2, t1, nxt] of TRIGRAMS) {{
          if (t2 === this.prev2WordLower && t1 === p1) scored.push([nxt, 3.6]);
        }}
      }}
      const dispMap = new Map(CONTRACTIONS);
      for (const [bp, bn, boost] of BIGRAMS) {{
        if (bp === p1) scored.push([dispMap.get(bn) || bn, boost]);
      }}
      scored.sort((a, b) => b[1] - a[1]);
      const out = [];
      for (const [w] of scored) {{
        if (!out.some((x) => x.toLowerCase() === w.toLowerCase())) {{
          out.push(w);
          if (out.length >= 3) break;
        }}
      }}
      for (const fb of ["the", "to", "and"]) {{
        if (out.length >= 3) break;
        if (!out.some((x) => x.toLowerCase() === fb)) out.push(fb);
      }}
      this.candidates = out.map((x) => ({{ text: x, score: 1, isLiteral: false, autoOk: false }}));
      this.showingNextPreds = true;
    }}

    wordCount() {{ return this.words.length; }}

    addSnippet(trig, exp) {{
      if (trig && trig.trim()) this.snippets.set(trig.trim().toLowerCase(), exp);
    }}

    setOneHanded(mode) {{
      this.oneHanded = mode;
      this.rebuildLayout();
    }}

    insertWord(rawAlpha, display, logFreq, isUser) {{
      const clean = rawAlpha.toLowerCase().replace(/[^a-z]/g, "");
      if (!clean) return;
      if (this.wordLookup.has(clean)) {{
        const id = this.wordLookup.get(clean);
        const e = this.words[id];
        if (isUser || logFreq > e.logFreq) {{
          e.display = display;
          e.logFreq = Math.max(e.logFreq, logFreq);
          e.isUser = e.isUser || isUser;
        }}
        return;
      }}
      let collapsedLen = 1, hasDouble = false;
      for (let i = 1; i < clean.length; i++) {{
        if (clean[i] !== clean[i - 1]) collapsedLen++;
        else hasDouble = true;
      }}
      const wid = this.words.length;
      this.words.push({{ canonical: clean, display, logFreq, isUser, collapsedLen, hasDouble }});
      this.wordLookup.set(clean, wid);
      if (clean.length >= 2) {{
        const bi = (clean.charCodeAt(0) - 97) * 26 + (clean.charCodeAt(clean.length - 1) - 97);
        this.swipeBuckets[bi].push(wid);
      }}
      let curr = 0;
      if (logFreq > this.nodes[0].maxSubtree) {{
        this.nodes[0].maxSubtree = logFreq;
        this.nodes[0].bestCompId = wid;
      }}
      for (let i = 0; i < clean.length; i++) {{
        const idx = clean.charCodeAt(i) - 97;
        let next = this.nodes[curr].children[idx];
        if (next === 0) {{
          next = this.nodes.length;
          this.nodes.push(new TrieNode());
          this.nodes[curr].children[idx] = next;
        }}
        curr = next;
        if (logFreq > this.nodes[curr].maxSubtree) {{
          this.nodes[curr].maxSubtree = logFreq;
          this.nodes[curr].bestCompId = wid;
        }}
      }}
      this.nodes[curr].wordId = wid;
    }}

    rebuildLayout() {{
      this.keys = [];
      // Exact Apple iOS Portrait Keyboard proportions (measured 1:1 from iPhone UIKeyboard):
      // 4-row canvas = 227pt (7pt top/bottom edge pad, 4 x 45pt keys, 3 x 11pt vertical row gaps)
      // 5-row canvas = 271pt (7pt top/bottom edge pad, 5 x 43.4pt keys, 4 x 10pt vertical gaps)
      const vPadEdge = this.showNumberRow ? (7.0 / 271.0) : (7.0 / 227.0);
      const vGap = this.showNumberRow ? (10.0 / 271.0) : (11.0 / 227.0);
      const rowH = this.showNumberRow ? (43.4 / 271.0) : (45.0 / 227.0);
      this.sigmaY = (rowH + vGap) * 0.33;

      // Horizontal metrics: 1.485% outer margin (~6.5pt), 1.345% inter-key gap (~6pt),
      // identical letter key width (8.4925%) across Rows 1, 2, and 3 so Z..M align directly under S..K.
      const marginX = 0.01485;
      const hGap = 0.01345;
      const alphaKw = (1.0 - 2.0 * marginX - 9.0 * hGap) / 10.0;

      let r = 0;
      const rowY = (idx) => vPadEdge + idx * (rowH + vGap);

      const pushFixedPitchRow = (items, y, h, isNum = false) => {{
        const n = items.length;
        const tw = n * alphaKw + (n - 1) * hGap;
        const sx = (1.0 - tw) * 0.5;
        items.forEach(([ch, sec], i) => {{
          const x = sx + i * (alphaKw + hGap);
          this.keys.push({{ kind: "char", lo: ch, hi: isNum ? ch : ch.toUpperCase(), secondary: sec, x, y, w: alphaKw, h, cx: x + alphaKw * 0.5, cy: y + h * 0.5 }});
        }});
      }};
      const pushAlphaRow = (items, y, h, sx, tw) => {{
        const gap = 0.01345;
        const kw = (tw - gap * (items.length - 1)) / items.length;
        items.forEach(([ch, sec], i) => {{
          const x = sx + i * (kw + gap);
          this.keys.push({{ kind: "char", lo: ch, hi: ch.toUpperCase(), secondary: sec, x, y, w: kw, h, cx: x + kw * 0.5, cy: y + h * 0.5 }});
        }});
      }};
      const pushSpecial = (kind, lo, hi, x, y, w, h) => {{
        this.keys.push({{ kind, lo, hi, secondary: null, x, y, w, h, cx: x + w * 0.5, cy: y + h * 0.5 }});
      }};

      if (this.showNumberRow) {{
        const nums = [['1','!'],['2','@'],['3','#'],['4','$'],['5','%'],['6','^'],['7','&'],['8','*'],['9','('],['0',')']];
        pushFixedPitchRow(nums, rowY(r++), rowH, true);
      }}

      const sideW = 0.11465;
      if (!this.symbolsMode) {{
        pushFixedPitchRow([['q','1'],['w','2'],['e','3'],['r','4'],['t','5'],['y','6'],['u','7'],['i','8'],['o','9'],['p','0']], rowY(r++), rowH);
        pushFixedPitchRow([['a','@'],['s','#'],['d','$'],['f','%'],['g','&'],['h','-'],['j','+'],['k','('],['l',')']], rowY(r++), rowH);
        const y3 = rowY(r++);
        pushSpecial("shift", "^", "^", marginX, y3, sideW, rowH);
        pushFixedPitchRow([['z','*'],['x','"'],['c',"'"],['v',':'],['b',';'],['n','!'],['m','?']], y3, rowH);
        pushSpecial("backspace", "<", "<", 1.0 - marginX - sideW, y3, sideW, rowH);
      }} else {{
        pushFixedPitchRow([['1',null],['2',null],['3',null],['4',null],['5',null],['6',null],['7',null],['8',null],['9',null],['0','+']], rowY(r++), rowH);
        pushFixedPitchRow([['-','_'],['/',null],[':',null],[';',null],['(',null],[')',null],['$',null],['&',null],['@',null],['"',null]], rowY(r++), rowH);
        const y3 = rowY(r++);
        pushSpecial("shift", "#", "#", marginX, y3, sideW, rowH);
        const s3Start = 0.1624125;
        pushAlphaRow([['.',null],[',',null],['?',null],['!',null],["'",null]], y3, rowH, s3Start, 1.0 - 2.0 * s3Start);
        pushSpecial("backspace", "<", "<", 1.0 - marginX - sideW, y3, sideW, rowH);
      }}

      // Row 4: Exact modern iPhone Face ID bottom key row: 123 (23.14%) | space (47.78%) | return (23.14%)
      const y4 = rowY(r);
      const cornerW = 0.23142;
      const spaceX = marginX + cornerW + marginX;
      const spaceW = 1.0 - 2.0 * spaceX;
      pushSpecial("symbols", "1", "A", marginX, y4, cornerW, rowH);
      pushSpecial("space", " ", " ", spaceX, y4, spaceW, rowH);
      pushSpecial("return", "\\n", "\\n", 1.0 - marginX - cornerW, y4, cornerW, rowH);

      const xScale = this.oneHanded === 0 ? 1.0 : 0.82;
      const xOff = this.oneHanded === 2 ? 0.18 : 0.0;
      this.sigmaX = 0.044 * xScale;
      if (xScale < 0.999) {{
        for (const k of this.keys) {{
          k.x = xOff + k.x * xScale;
          k.w *= xScale;
          k.cx = k.x + k.w * 0.5;
        }}
      }}
    }}

    isStructuredLiteralContext() {{
      if (this.activeRaw.startsWith(":")) return false;
      const tok = this.contextTail.split(/\\s+/).pop() || this.activeRaw;
      if (!tok) return false;
      if (tok.startsWith("@") || tok.startsWith("#") || tok.startsWith("/") ||
          tok.includes("://") || tok.includes("www.") || tok.includes("_") ||
          (tok.includes(".") && tok.length > 1) || (tok.includes("@") && tok.length > 1)) return true;
      if (this.activeRaw.length >= 3 && /[A-Z]/.test(this.activeRaw.slice(1))) return true;
      return false;
    }}

    nearestKey(x, y) {{
      let best = this.keys[0], bestD = Infinity;
      for (const k of this.keys) {{
        const cx = Math.min(Math.max(x, k.x), k.x + k.w);
        const cy = Math.min(Math.max(y, k.y), k.y + k.h);
        const dx = x - cx, dy = y - cy;
        const dxc = (x - k.cx) * 0.12, dyc = (y - k.cy) * 0.12;
        const d = dx * dx + dy * dy + dxc * dxc + dyc * dyc;
        if (d < bestD) {{ bestD = d; best = k; }}
      }}
      return best;
    }}

    spatialAlphaDist(x, y) {{
      const invX = 0.5 / (this.sigmaX * this.sigmaX);
      const invY = 0.5 / (this.sigmaY * this.sigmaY);
      const out = [];
      for (const k of this.keys) {{
        if (k.kind === "char" && /^[a-z]$/i.test(k.lo)) {{
          const idx = k.lo.toLowerCase().charCodeAt(0) - 97;
          const [ox, oy] = this.calibEnabled ? this.calibOffsets[idx] : [0, 0];
          const dx = x - (k.cx + ox), dy = y - (k.cy + oy);
          const lp = -(dx * dx * invX + dy * dy * invY);
          if (lp > -6.5) out.push([k.lo.toLowerCase(), lp]);
        }}
      }}
      out.sort((a, b) => b[1] - a[1]);
      return out.slice(0, 6);
    }}

    observeCalibration(canonicalLower, taps) {{
      if (!this.calibEnabled || canonicalLower.length < 3 || canonicalLower.length !== taps.length) return;
      for (let i = 0; i < canonicalLower.length; i++) {{
        const code = canonicalLower.charCodeAt(i) - 97;
        if (code < 0 || code >= 26) continue;
        const ch = canonicalLower[i];
        const k = this.keys.find((x) => x.kind === "char" && x.lo === ch);
        if (!k) continue;
        const ex = taps[i][0] - k.cx, ey = taps[i][1] - k.cy;
        if (Math.abs(ex) <= 0.068 && Math.abs(ey) <= 0.078) {{
          const [ox, oy] = this.calibOffsets[code];
          const nx = this.calibCounts[code] === 0 ? ex * 0.25 : 0.94 * ox + 0.06 * ex;
          const ny = this.calibCounts[code] === 0 ? ey * 0.25 : 0.94 * oy + 0.06 * ey;
          this.calibOffsets[code] = [
            Math.max(-0.032, Math.min(0.032, nx)),
            Math.max(-0.038, Math.min(0.038, ny)),
          ];
          this.calibCounts[code]++;
        }}
      }}
    }}

    exportCalibration() {{
      return {{
        enabled: this.calibEnabled,
        keys: this.calibOffsets.map(([dx, dy], i) => ({{
          ch: String.fromCharCode(97 + i), dx, dy, n: this.calibCounts[i]
        }}))
      }};
    }}

    searchPaletteNamed(query = "", limit = 6) {{
      const q = (query || "").trim().toLowerCase();
      const maxN = Math.max(1, Math.min(20, limit));
      const out = [];
      if (!q) {{
        const picks = [
          ["🫡", "salute"], ["🔥", "fire"], ["💀", "skull"],
          ["😂", "joy"], ["🦀", "crab"], ["🚀", "rocket"]
        ];
        for (const r of this.paletteRecents) {{
          if (out.length >= maxN) break;
          const found = CATALOG.find((e) => e.glyph === r);
          const nm = found ? found.keywords.split(/\\s+/)[0] : "recent";
          out.push({{ glyph: r, name: nm }});
        }}
        for (const [g, nm] of picks) {{
          if (out.length >= maxN) break;
          if (!out.some((x) => x.glyph === g)) out.push({{ glyph: g, name: nm }});
        }}
        return out;
      }}
      const scored = [];
      if (this.emojiShortMap.has(q)) {{
        scored.push([this.emojiShortMap.get(q), q, 130]);
      }}
      CATALOG.forEach((e, idx) => {{
        let best = 0;
        let matchedKw = e.keywords.split(/\\s+/)[0];
        for (const kw of e.keywords.split(/\\s+/)) {{
          if (kw === q) {{ if (105 > best) {{ best = 105; matchedKw = kw; }} }}
          else if (kw.startsWith(q)) {{ if (70 > best) {{ best = 70; matchedKw = kw; }} }}
          else if (q.length >= 3 && kw.includes(q)) {{ if (35 > best) {{ best = 35; matchedKw = kw; }} }}
        }}
        if (best > 0) {{
          const mru = this.paletteRecents.includes(e.glyph) ? 15 : 0;
          scored.push([e.glyph, matchedKw, best + mru - Math.floor(idx / 20)]);
        }}
      }});
      scored.sort((a, b) => b[2] - a[2]);
      for (const [g, nm] of scored) {{
        if (!out.some((x) => x.glyph === g)) {{
          out.push({{ glyph: g, name: nm }});
          if (out.length >= maxN) break;
        }}
      }}
      return out;
    }}

    startInlineEmojiSearch() {{
      const res = {{ delete_back: 0, insert: "", cursor_delta: 0, globe: false, layout_changed: false }};
      if (this.activeRaw.startsWith("::")) {{
        // Cancel inline `::` search cleanly!
        const n = Array.from(this.activeRaw).length;
        this.contextTail = Array.from(this.contextTail).slice(0, -n).join("");
        res.delete_back = n;
        this.activeRaw = ""; this.activeTaps = [];
        this.populateNextWords();
        return this.pack(res);
      }}
      if (this.activeRaw) {{
        this.commitWithDelim(" ", true, res);
      }} else if (this.justSwiped) {{
        this.justSwiped = null;
        res.insert += " "; this.contextTail += " ";
      }}
      this.activeRaw = "::";
      this.activeTaps = [[0.5, 0.5], [0.5, 0.5]];
      this.contextTail += "::";
      res.insert += "::";
      this.recomputeCandidates();
      return this.pack(res);
    }}

    searchPalette(query = "", category = "all", limit = 80) {{
      const q = (query || "").trim().toLowerCase();
      const cat = (category || "all").trim().toLowerCase();
      const maxN = Math.max(1, Math.min(120, limit));
      let items = [];
      if (!q) {{
        if (cat === "recents") items = this.paletteRecents.slice(0, maxN);
        else {{
          if (!cat || cat === "all") items.push(...this.paletteRecents.slice(0, maxN));
          for (const e of CATALOG) {{
            if (items.length >= maxN) break;
            if (cat && cat !== "all" && e.category !== cat) continue;
            if (!items.includes(e.glyph)) items.push(e.glyph);
          }}
        }}
      }} else {{
        const scored = [];
        CATALOG.forEach((e, idx) => {{
          if (cat && cat !== "all" && e.category !== cat) return;
          let best = 0;
          for (const kw of e.keywords.split(/\\s+/)) {{
            if (kw === q) best = Math.max(best, 100);
            else if (kw.startsWith(q)) best = Math.max(best, 65);
            else if (q.length >= 3 && kw.includes(q)) best = Math.max(best, 30);
          }}
          if (best > 0) {{
            const mru = this.paletteRecents.includes(e.glyph) ? 15 : 0;
            scored.push([e.glyph, best + mru - Math.floor(idx / 20)]);
          }}
        }});
        scored.sort((a, b) => b[1] - a[1]);
        items = scored.slice(0, maxN).map((x) => x[0]);
      }}
      return {{ items, clipboard: this.clipboardRing.slice() }};
    }}

    insertPaletteItem(text) {{
      const res = {{ delete_back: 0, insert: "", globe: false, layout_changed: false }};
      if (!text) return this.pack(res);
      if (this.justSwiped) {{
        this.justSwiped = null;
        res.insert += " "; this.contextTail += " ";
      }}
      this.paletteRecents = [text, ...this.paletteRecents.filter((x) => x !== text)].slice(0, 16);
      res.insert += text;
      this.contextTail += text;
      this.lastUndo = null;
      this.populateNextWords();
      return this.pack(res);
    }}

    pushClipboard(clip) {{
      const t = (clip || "").trim();
      if (!t) return;
      const b = Array.from(t).slice(0, 280).join("");
      this.clipboardRing = [b, ...this.clipboardRing.filter((x) => x !== b)].slice(0, 8);
    }}

    clearClipboard() {{ this.clipboardRing = []; }}

    recordHistory(deletedText, insertedText) {{
      if (!deletedText && !insertedText) return;
      this.redoStack = [];
      if (this.undoStack.length >= 32) this.undoStack.shift();
      this.undoStack.push({{ del: deletedText, ins: insertedText }});
    }}

    wrapWithPair(openStr, closeStr) {{
      const res = {{ delete_back: 0, insert: "", cursor_delta: 0, globe: false, layout_changed: false }};
      if (!openStr && !closeStr) return this.pack(res);
      if (this.activeRaw) {{
        const w = this.activeRaw;
        const oldLen = Array.from(w).length;
        this.contextTail = Array.from(this.contextTail).slice(0, -oldLen).join("");
        const wrapped = openStr + w + closeStr;
        this.recordHistory(w, wrapped);
        this.contextTail += wrapped;
        res.delete_back = oldLen; res.insert = wrapped;
        this.activeRaw = ""; this.activeTaps = [];
        this.populateNextWords();
        return this.pack(res);
      }}
      if (this.justSwiped) {{
        const tChars = Array.from(this.contextTail);
        const n = this.justSwiped.wordChars;
        this.justSwiped = null;
        if (tChars.length >= n) {{
          const w = tChars.slice(-n).join("");
          this.contextTail = tChars.slice(0, -n).join("");
          const wrapped = openStr + w + closeStr;
          this.recordHistory(w, wrapped);
          this.contextTail += wrapped;
          res.delete_back = n; res.insert = wrapped;
          this.populateNextWords();
          return this.pack(res);
        }}
      }}
      const pair = openStr + closeStr;
      this.recordHistory("", pair);
      this.contextTail += openStr;
      res.insert = pair;
      res.cursor_delta = -Array.from(closeStr).length;
      return this.pack(res);
    }}

    undoAction() {{
      const res = {{ delete_back: 0, insert: "", cursor_delta: 0, globe: false, layout_changed: true }};
      const rec = this.undoStack.pop();
      if (!rec) return this.pack(res);
      const insLen = Array.from(rec.ins).length;
      this.contextTail = Array.from(this.contextTail).slice(0, -insLen).join("") + rec.del;
      res.delete_back = insLen; res.insert = rec.del;
      this.redoStack.push(rec);
      this.activeRaw = ""; this.activeTaps = []; this.justSwiped = null; this.lastUndo = null;
      this.updateAutoShift(); this.populateNextWords();
      return this.pack(res);
    }}

    redoAction() {{
      const res = {{ delete_back: 0, insert: "", cursor_delta: 0, globe: false, layout_changed: true }};
      const rec = this.redoStack.pop();
      if (!rec) return this.pack(res);
      const delLen = Array.from(rec.del).length;
      this.contextTail = delLen > 0 ? Array.from(this.contextTail).slice(0, -delLen).join("") + rec.ins : this.contextTail + rec.ins;
      res.delete_back = delLen; res.insert = rec.ins;
      this.undoStack.push(rec);
      this.activeRaw = ""; this.activeTaps = []; this.justSwiped = null;
      this.updateAutoShift(); this.populateNextWords();
      return this.pack(res);
    }}

    cycleWordCase(w) {{
      if (!/[a-zA-Z]/.test(w)) return [w, "lower"];
      const alphas = Array.from(w).filter((c) => /[a-zA-Z]/.test(c));
      const allLow = alphas.every((c) => c === c.toLowerCase());
      const allUp = alphas.length > 1 && alphas.every((c) => c === c.toUpperCase());
      if (allLow) return [w.charAt(0).toUpperCase() + w.slice(1).toLowerCase(), "shift"];
      if (!allUp) return [w.toUpperCase(), "caps"];
      return [w.toLowerCase(), "lower"];
    }}

    applyCasing(disp, initShift, allCaps) {{
      if (allCaps) return disp.toUpperCase();
      if (initShift && !/[A-Z]/.test(disp.slice(1))) return disp.charAt(0).toUpperCase() + disp.slice(1);
      return disp;
    }}

    bigramBoost(prev, cand) {{
      return prev ? (this.bigramMap.get(prev + " " + cand) || 0) : 0;
    }}

    // --- Banded-DTW + Corner-Anchor Swipe Decoder ---
    decodeSwipe(rawPts, initShift, allCaps) {{
      if (rawPts.length < 3 || this.symbolsMode) return [];
      const centers = new Array(26);
      for (const k of this.keys) {{
        if (k.kind === "char" && /^[a-z]$/i.test(k.lo)) centers[k.lo.charCodeAt(0) - 97] = [k.cx, k.cy];
      }}
      if (!centers[0]) return [];

      const clean = [rawPts[0]];
      let userArc = 0;
      for (let i = 1; i < rawPts.length; i++) {{
        const p = clean[clean.length - 1];
        const seg = Math.hypot(rawPts[i][0] - p[0], rawPts[i][1] - p[1]);
        if (seg >= 0.006) {{ userArc += seg; clean.push(rawPts[i]); }}
      }}
      if (userArc < 0.14 || clean.length < 2) return [];

      const smooth = clean.map((p) => [p[0], p[1]]);
      if (clean.length >= 4) {{
        for (let i = 1; i < clean.length - 1; i++) {{
          const dp = (clean[i][0] - clean[i - 1][0]) ** 2 + (clean[i][1] - clean[i - 1][1]) ** 2;
          const dn = (clean[i + 1][0] - clean[i][0]) ** 2 + (clean[i + 1][1] - clean[i][1]) ** 2;
          if (dp < 0.0056 && dn < 0.0056) {{
            smooth[i][0] = 0.25 * clean[i - 1][0] + 0.5 * clean[i][0] + 0.25 * clean[i + 1][0];
            smooth[i][1] = 0.25 * clean[i - 1][1] + 0.5 * clean[i][1] + 0.25 * clean[i + 1][1];
          }}
        }}
      }}

      // Extract corners
      const corners = [];
      let anc = 0;
      for (let i = 1; i < smooth.length - 1; i++) {{
        const d1 = Math.hypot(smooth[i][0] - smooth[anc][0], smooth[i][1] - smooth[anc][1]);
        if (d1 < 0.042) continue;
        let nextPt = null, d2 = 0;
        for (let j = i + 1; j < smooth.length; j++) {{
          const dd = Math.hypot(smooth[j][0] - smooth[i][0], smooth[j][1] - smooth[i][1]);
          if (dd >= 0.042) {{ nextPt = smooth[j]; d2 = dd; break; }}
        }}
        if (!nextPt) break;
        const ux = (smooth[i][0] - smooth[anc][0]) / d1, uy = (smooth[i][1] - smooth[anc][1]) / d1;
        const vx = (nextPt[0] - smooth[i][0]) / d2, vy = (nextPt[1] - smooth[i][1]) / d2;
        if (ux * vx + uy * vy < 0.58) {{
          const lastC = corners[corners.length - 1];
          if (!lastC || ((smooth[i][0] - lastC[0]) ** 2 + (smooth[i][1] - lastC[1]) ** 2 >= 0.0036)) {{
            corners.push(smooth[i]);
          }}
        }}
        anc = i;
      }}
      if (corners.length > 10) corners.length = 10;

      const resample = (pts) => {{
        const out = new Array(N_RESAMPLE);
        if (pts.length === 1) {{ for (let k = 0; k < N_RESAMPLE; k++) out[k] = pts[0]; return out; }}
        const cum = [0];
        let tot = 0;
        for (let i = 1; i < pts.length; i++) {{
          tot += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
          cum.push(tot);
        }}
        if (tot < 1e-5) {{ for (let k = 0; k < N_RESAMPLE; k++) out[k] = pts[0]; return out; }}
        let si = 0;
        for (let k = 0; k < N_RESAMPLE; k++) {{
          const target = tot * k / (N_RESAMPLE - 1);
          while (si + 1 < cum.length - 1 && cum[si + 1] < target) si++;
          const sl = Math.max(1e-6, cum[si + 1] - cum[si]);
          const t = Math.min(1, Math.max(0, (target - cum[si]) / sl));
          out[k] = [pts[si][0] + t * (pts[si + 1][0] - pts[si][0]), pts[si][1] + t * (pts[si + 1][1] - pts[si][1])];
        }}
        return out;
      }};

      const userRes = resample(smooth);
      const topAlpha = (pt, sig, k) => {{
        const inv = 0.5 / (sig * sig);
        const arr = [];
        for (let i = 0; i < 26; i++) {{
          const d2 = (pt[0] - centers[i][0]) ** 2 + (pt[1] - centers[i][1]) ** 2;
          arr.push([i, -d2 * inv]);
        }}
        arr.sort((a, b) => b[1] - a[1]);
        return arr.slice(0, k);
      }};

      const sCands = topAlpha(smooth[0], 0.044, 5);
      const eCands = topAlpha(smooth[smooth.length - 1], 0.048, 5);
      const keyDist = new Float32Array(26 * 26);
      for (let a = 0; a < 26; a++) {{
        for (let b = 0; b < 26; b++) {{
          keyDist[a * 26 + b] = Math.hypot(centers[a][0] - centers[b][0], centers[a][1] - centers[b][1]);
        }}
      }}
      const dp = new Float32Array(N_RESAMPLE * N_RESAMPLE);
      const scored = [];

      for (const [si, slp] of sCands) {{
        for (const [ei, elp] of eCands) {{
          if (slp + elp < -3.4) continue;
          const bucket = this.swipeBuckets[si * 26 + ei];
          const lim = bucket.length;
          for (let bi = 0; bi < lim; bi++) {{
            const wid = bucket[bi];
            const entry = this.words[wid];
            if (entry.collapsedLen + 1 < corners.length) continue;

            let prevIdx = entry.canonical.charCodeAt(0) - 97, idealArc = 0;
            for (let c = 1; c < entry.canonical.length; c++) {{
              const curIdx = entry.canonical.charCodeAt(c) - 97;
              if (curIdx !== prevIdx) {{
                idealArc += keyDist[prevIdx * 26 + curIdx];
                prevIdx = curIdx;
              }}
            }}
            const ratio = (userArc + 0.14) / (idealArc + 0.14);
            if (ratio < 0.60 || ratio > 1.68) continue;

            const ideal = [];
            let prevCode = -1;
            for (let c = 0; c < entry.canonical.length; c++) {{
              const code = entry.canonical.charCodeAt(c) - 97;
              if (code !== prevCode) {{ ideal.push(centers[code]); prevCode = code; }}
            }}

            const idealRes = resample(ideal);
            dp.fill(Infinity);
            dp[0] = (userRes[0][0] - idealRes[0][0]) ** 2 + (userRes[0][1] - idealRes[0][1]) ** 2;
            for (let i = 0; i < N_RESAMPLE; i++) {{
              const rowOff = i * N_RESAMPLE;
              const jMin = Math.max(0, i - DTW_BAND), jMax = Math.min(N_RESAMPLE - 1, i + DTW_BAND);
              for (let j = jMin; j <= jMax; j++) {{
                if (i === 0 && j === 0) continue;
                const cost = (userRes[i][0] - idealRes[j][0]) ** 2 + (userRes[i][1] - idealRes[j][1]) ** 2;
                let prev = Infinity;
                if (i > 0 && dp[(i - 1) * N_RESAMPLE + j] < prev) prev = dp[(i - 1) * N_RESAMPLE + j];
                if (j > 0 && dp[rowOff + j - 1] < prev) prev = dp[rowOff + j - 1];
                if (i > 0 && j > 0 && dp[(i - 1) * N_RESAMPLE + j - 1] < prev) prev = dp[(i - 1) * N_RESAMPLE + j - 1];
                dp[rowOff + j] = cost + prev;
              }}
            }}
            const dtwMse = dp[N_RESAMPLE * N_RESAMPLE - 1] / N_RESAMPLE;

            let cornerPen = 0;
            for (const [cx, cy] of corners) {{
              let minD2 = Infinity;
              for (const [vx, vy] of ideal) {{
                const d2 = (cx - vx) ** 2 + (cy - vy) ** 2;
                if (d2 < minD2) minD2 = d2;
              }}
              if (minD2 > 0.0016) cornerPen += (minD2 - 0.0016) * 210.0;
            }}

            let vertPen = 0;
            if (ideal.length >= 3) {{
              for (let v = 1; v < ideal.length - 1; v++) {{
                const [vx, vy] = ideal[v];
                let minD2 = Infinity;
                for (const [ux, uy] of userRes) {{
                  const d2 = (vx - ux) ** 2 + (vy - uy) ** 2;
                  if (d2 < minD2) minD2 = d2;
                }}
                if (minD2 > 0.0014) vertPen += (minD2 - 0.0014) * 185.0;
              }}
            }}

            const lenPen = (Math.abs(userArc - idealArc) / (idealArc + 0.22)) * 2.60;
            const total = -dtwMse * 340.0 - cornerPen - vertPen - lenPen +
              (slp + elp) * 0.95 + entry.logFreq * 0.58 +
              this.bigramBoost(this.prevWordLower, entry.canonical) * 0.95 +
              (entry.isUser ? 1.4 : 0) + ((entry.hasDouble && rawPts.length >= 14) ? 0.18 : 0);
            scored.push([wid, total]);
          }}
        }}
      }}
      scored.sort((a, b) => b[1] - a[1]);
      const out = [];
      for (const [wid, sc] of scored) {{
        const fmt = this.applyCasing(this.words[wid].display, initShift, allCaps);
        if (!out.some((x) => x.text === fmt)) {{
          out.push({{ text: fmt, score: sc, isLiteral: false, autoOk: true }});
          if (out.length >= 3) break;
        }}
      }}
      return out;
    }}

    onSwipe(points, tsMs) {{
      const res = {{ delete_back: 0, insert: "", globe: false, layout_changed: false }};
      if (!this.swipeEnabled || points.length < 3 || this.symbolsMode) return this.pack(res);
      if (this.activeRaw) this.commitWithDelim(" ", true, res);

      const needsSpace = !!this.justSwiped ||
        (this.contextTail.length > 0 && !/[\\s(\\[\\"'@#/]$/.test(this.contextTail));
      const trimmed = this.contextTail.replace(/ +$/, "");
      const initShift = needsSpace
        ? (trimmed.endsWith(".") || trimmed.endsWith("!") || trimmed.endsWith("?"))
        : (this.shift !== "lower");
      const allCaps = this.shift === "caps";

      const cands = this.decodeSwipe(points, initShift, allCaps);
      if (!cands.length) return this.pack(res);
      const best = cands[0];

      if (needsSpace) {{ res.insert += " "; this.contextTail += " "; }}
      res.insert += best.text;
      this.contextTail += best.text;
      this.recordHistory("", res.insert);
      if (this.shift === "shift") {{ this.shift = "lower"; res.layout_changed = true; }}

      const lastAlpha = best.text.toLowerCase().replace(/[^a-z]/g, "");
      if (lastAlpha) {{
        this.recordPersonalTransition(this.prevWordLower, best.text);
        this.prev2WordLower = this.prevWordLower;
        this.prevWordLower = lastAlpha;
      }}

      const wordChars = Array.from(best.text).length;
      this.justSwiped = {{ totalChars: wordChars + (needsSpace ? 1 : 0), wordChars }};
      this.lastUndo = null;
      this.showingNextPreds = false;
      this.candidates = cands;
      res.telemetry = {{ kind: "swipe", raw: best.text, final: best.text, alts: cands.map((c) => c.text), did_autocorrect: false }};
      return this.pack(res);
    }}

    recomputeCandidates() {{
      this.showingNextPreds = false;
      const raw = this.activeRaw;
      if (!raw) {{ this.populateNextWords(); return; }}
      if (this.isStructuredLiteralContext()) {{
        this.candidates = [{{ text: raw, score: 10, isLiteral: true, autoOk: false }}];
        return;
      }}
      const rawLower = raw.toLowerCase();
      if (this.snippets.has(rawLower)) {{
        this.candidates = [
          {{ text: this.snippets.get(rawLower), score: 25, isLiteral: false, autoOk: true }},
          {{ text: raw, score: 10, isLiteral: true, autoOk: false }},
        ];
        return;
      }}
      if (raw.startsWith("::")) {{
        const cq = raw.slice(2).replace(/^:+|:+$/g, "").toLowerCase();
        const m = [];
        if (!cq) {{
          for (const g of this.searchPalette("", "all", 3).items) {{
            m.push({{ text: g, score: 15, isLiteral: false, autoOk: false }});
          }}
        }} else {{
          if (this.emojiShortMap.has(cq)) {{
            m.push({{ text: this.emojiShortMap.get(cq), score: 120, isLiteral: false, autoOk: true }});
          }}
          for (const g of this.searchPalette(cq, "all", 4).items) {{
            if (!m.some((x) => x.text === g)) {{
              const first = m.length === 0;
              m.push({{ text: g, score: first ? 100 : 80, isLiteral: false, autoOk: first }});
            }}
            if (m.length >= 2) break;
          }}
          m.push({{ text: raw, score: 5, isLiteral: true, autoOk: false }});
        }}
        this.candidates = m;
        return;
      }}
      if (raw.startsWith(":") && raw.length > 1) {{
        const sub = raw.slice(1).toLowerCase();
        const m = [];
        for (const [code, emo] of EMOJI_SHORTCODES) {{
          if (code.startsWith(sub)) {{
            m.push({{ text: emo, score: 20 - code.length * 0.1, isLiteral: false, autoOk: code === sub }});
            if (m.length >= 2) break;
          }}
        }}
        m.push({{ text: raw, score: 5, isLiteral: true, autoOk: false }});
        this.candidates = m;
        return;
      }}
      if (!/^[a-zA-Z]+$/.test(raw) || this.activeTaps.length !== raw.length) {{
        this.candidates = [{{ text: raw, score: 10, isLiteral: true, autoOk: false }}];
        return;
      }}

      const scored = new Map();
      const upsert = (txt, sc, autoOk) => {{
        const cur = scored.get(txt);
        if (!cur) scored.set(txt, {{ text: txt, score: sc, autoOk }});
        else {{ cur.score = Math.max(cur.score, sc); cur.autoOk = cur.autoOk || autoOk; }}
      }};

      let litSpatial = 0;
      for (let i = 0; i < this.activeTaps.length; i++) {{
        const [tx, ty] = this.activeTaps[i];
        const dist = this.spatialAlphaDist(tx, ty);
        const hit = dist.find(([c]) => c === rawLower[i]);
        litSpatial += hit ? hit[1] : -5.0;
      }}
      const avgLit = litSpatial / this.activeTaps.length;
      let rawKnownClean = false;

      if (this.wordLookup.has(rawLower)) {{
        const e = this.words[this.wordLookup.get(rawLower)];
        const sc = litSpatial + e.logFreq * 0.65 + this.bigramBoost(this.prevWordLower, e.canonical) + this.personalBoost(this.prevWordLower, e.canonical) + (e.isUser ? 12.0 : 0.85);
        const fmt = this.applyCasing(e.display, this.activeInitShift, this.activeAllCaps);
        upsert(fmt, sc, e.display !== raw);
        if (avgLit > -0.80 || e.isUser) rawKnownClean = true;
      }}

      let beam = [{{ node: 0, lp: 0 }}];
      for (const [tx, ty] of this.activeTaps) {{
        const dist = this.spatialAlphaDist(tx, ty);
        const next = [];
        for (const st of beam) {{
          const chArr = this.nodes[st.node].children;
          for (const [ch, lp] of dist) {{
            const child = chArr[ch.charCodeAt(0) - 97];
            if (child !== 0) next.push({{ node: child, lp: st.lp + lp }});
          }}
        }}
        next.sort((a, b) => (b.lp + this.nodes[b.node].maxSubtree * 0.35) - (a.lp + this.nodes[a.node].maxSubtree * 0.35));
        beam = next.slice(0, 32);
        if (!beam.length) break;
      }}

      for (const st of beam) {{
        const nd = this.nodes[st.node];
        if (nd.wordId >= 0) {{
          const e = this.words[nd.wordId];
          upsert(this.applyCasing(e.display, this.activeInitShift, this.activeAllCaps), st.lp + e.logFreq * 0.65 + this.bigramBoost(this.prevWordLower, e.canonical), true);
        }}
        if (this.activeTaps.length >= 2 && nd.bestCompId >= 0 && nd.bestCompId !== nd.wordId) {{
          const e = this.words[nd.bestCompId];
          const extra = e.canonical.length - this.activeTaps.length;
          if (extra >= 1 && extra <= 5) {{
            upsert(this.applyCasing(e.display, this.activeInitShift, this.activeAllCaps), st.lp + e.logFreq * 0.60 + this.bigramBoost(this.prevWordLower, e.canonical) - 1.35 * extra, false);
          }}
        }}
      }}

      if (rawLower.length >= 2 && rawLower.length <= 28) {{
        for (let i = 0; i < rawLower.length - 1; i++) {{
          if (rawLower[i] === rawLower[i + 1]) continue;
          const sw = rawLower.slice(0, i) + rawLower[i + 1] + rawLower[i] + rawLower.slice(i + 2);
          if (this.wordLookup.has(sw)) {{
            const e = this.words[this.wordLookup.get(sw)];
            upsert(this.applyCasing(e.display, this.activeInitShift, this.activeAllCaps), litSpatial - 0.55 + e.logFreq * 0.65 + this.bigramBoost(this.prevWordLower, e.canonical) + this.personalBoost(this.prevWordLower, e.canonical), true);
          }}
        }}
        if (!rawKnownClean && rawLower.length <= 18) {{
          const centers = new Array(26);
          for (const k of this.keys) {{
            if (k.kind === "char" && /^[a-z]$/i.test(k.lo)) centers[k.lo.charCodeAt(0) - 97] = [k.cx, k.cy];
          }}
          if (centers[0]) {{
            for (let pos = 0; pos < rawLower.length; pos++) {{
              const origIdx = rawLower.charCodeAt(pos) - 97;
              if (origIdx < 0 || origIdx >= 26) continue;
              const [ox, oy] = centers[origIdx];
              for (let ci = 0; ci < 26; ci++) {{
                if (ci === origIdx) continue;
                const dist = Math.hypot(ox - centers[ci][0], oy - centers[ci][1]);
                if (dist <= 0.30) {{
                  const candW = rawLower.slice(0, pos) + String.fromCharCode(97 + ci) + rawLower.slice(pos + 1);
                  if (this.wordLookup.has(candW)) {{
                    const e = this.words[this.wordLookup.get(candW)];
                    const sc = litSpatial - (0.85 + dist * 3.2) + e.logFreq * 0.65 + this.bigramBoost(this.prevWordLower, e.canonical) + this.personalBoost(this.prevWordLower, e.canonical);
                    upsert(this.applyCasing(e.display, this.activeInitShift, this.activeAllCaps), sc, true);
                  }}
                }}
              }}
            }}
          }}
        }}
      }}

      if (rawLower.length >= 4 && rawLower.length <= 28 && !rawKnownClean) {{
        for (let k = 1; k < rawLower.length - 1; k++) {{
          const l = rawLower.slice(0, k), r = rawLower.slice(k);
          if (this.wordLookup.has(l) && this.wordLookup.has(r)) {{
            const e1 = this.words[this.wordLookup.get(l)], e2 = this.words[this.wordLookup.get(r)];
            if (e1.logFreq > -2.4 && e2.logFreq > -2.4) {{
              const joined = this.applyCasing(e1.display, this.activeInitShift, this.activeAllCaps) + " " + (this.activeAllCaps ? e2.display.toUpperCase() : e2.display);
              upsert(joined, litSpatial - 0.85 + (e1.logFreq + e2.logFreq) * 0.55 + this.bigramBoost(e1.canonical, e2.canonical), true);
            }}
          }}
          if ("cvbnm".includes(rawLower[k])) {{
            const r2 = rawLower.slice(k + 1);
            if (r2 && this.wordLookup.has(l) && this.wordLookup.has(r2)) {{
              const e1 = this.words[this.wordLookup.get(l)], e2 = this.words[this.wordLookup.get(r2)];
              if (e1.logFreq > -2.2 && e2.logFreq > -2.2) {{
                const joined = this.applyCasing(e1.display, this.activeInitShift, this.activeAllCaps) + " " + (this.activeAllCaps ? e2.display.toUpperCase() : e2.display);
                upsert(joined, litSpatial - 0.65 + (e1.logFreq + e2.logFreq) * 0.55 + this.bigramBoost(e1.canonical, e2.canonical), true);
              }}
            }}
          }}
        }}
      }}

      const arr = Array.from(scored.values()).sort((a, b) => b.score - a.score);
      const out = [];
      const oovBase = rawKnownClean ? litSpatial : litSpatial - 3.8;

      if (rawKnownClean) {{
        const idx = arr.findIndex((x) => x.text.toLowerCase().replace(/[^a-z]/g, "") === rawLower);
        if (idx >= 0) {{
          const c = arr.splice(idx, 1)[0];
          const isLit = c.text === raw;
          out.push({{ text: c.text, score: c.score + 2, isLiteral: isLit, autoOk: c.autoOk && !isLit }});
        }}
      }}
      for (const c of arr) {{
        if (out.length >= 3) break;
        if (out.some((o) => o.text === c.text)) continue;
        const isLit = c.text === raw;
        out.push({{ text: c.text, score: c.score, isLiteral: isLit, autoOk: c.autoOk && c.score >= oovBase && !isLit }});
      }}
      if (!out.some((o) => o.text === raw)) {{
        const lit = {{ text: raw, score: litSpatial, isLiteral: true, autoOk: false }};
        if (out.length <= 1) out.push(lit);
        else {{ out.splice(2); out.splice(1, 0, lit); }}
      }}
      out.splice(3);

      // Slot-3 semantic emoji hint
      if (out[0]) {{
        const emo = this.wordEmojiMap.get(out[0].text.toLowerCase());
        if (emo && !out.some((o) => o.text === emo)) {{
          const ec = {{ text: emo, score: -10, isLiteral: false, autoOk: false }};
          if (out.length < 3) out.push(ec);
          else out[2] = ec;
        }}
      }}
      this.candidates = out;
    }}

    updateAutoShift() {{
      if (this.shift === "caps" || this.activeRaw.length > 0) return;
      if (!this.contextTail.endsWith(" ") && this.isStructuredLiteralContext()) {{
        this.shift = "lower";
        return;
      }}
      const t = this.contextTail.replace(/ +$/, "");
      const should = !this.contextTail || this.contextTail.endsWith("\\n") ||
        (this.contextTail.endsWith(" ") && (t.endsWith(".") || t.endsWith("!") || t.endsWith("?")));
      this.shift = should ? "shift" : "lower";
    }}

    commitWithDelim(delim, allowAuto, res) {{
      if (!this.activeRaw) {{
        res.insert += delim;
        this.contextTail += delim;
        this.lastUndo = null;
        return;
      }}
      const effectiveAuto = this.autocorrect && allowAuto && !this.isStructuredLiteralContext();
      const orig = this.activeRaw;
      let finalWord = orig, didAuto = false;
      if (effectiveAuto && this.candidates[0] && this.candidates[0].autoOk && this.candidates[0].text !== orig) {{
        finalWord = this.candidates[0].text;
        didAuto = true;
      }}
      if (didAuto) {{
        const origLen = Array.from(orig).length;
        this.contextTail = Array.from(this.contextTail).slice(0, -origLen).join("");
        res.delete_back = origLen;
        const committed = finalWord + delim;
        this.recordHistory(orig, committed);
        res.insert += committed;
        this.contextTail += committed;
        this.lastUndo = {{ orig, committed, autoShifted: this.activeInitShift && !this.activeAllCaps }};
      }} else {{
        res.insert += delim;
        this.contextTail += delim;
        this.lastUndo = null;
      }}
      res.telemetry = {{ kind: "tap", raw: orig, final: finalWord, did_autocorrect: didAuto, delim }};
      const lastTok = finalWord.split(/\\s+/).pop().toLowerCase().replace(/[^a-z]/g, "");
      if (lastTok) {{
        if (!finalWord.includes(" ") && this.wordLookup.has(lastTok)) {{
          this.observeCalibration(lastTok, this.activeTaps);
        }}
        this.recordPersonalTransition(this.prevWordLower, finalWord);
        this.prev2WordLower = this.prevWordLower;
        this.prevWordLower = lastTok;
      }}
      this.activeRaw = ""; this.activeTaps = []; this.candidates = []; this.showingNextPreds = false;
    }}

    handleChar(baseCh, x, y, fromSec, res) {{
      if (baseCh === ":") {{
        if (this.activeRaw === ":") {{
          this.activeRaw += ":"; this.activeTaps.push([x, y]); this.contextTail += ":"; res.insert += ":";
          this.recomputeCandidates();
          return;
        }}
        if (this.activeRaw.startsWith("::") && this.activeRaw.length > 2) {{
          const inner = this.activeRaw.slice(2).toLowerCase();
          const emo = this.emojiShortMap.get(inner) || this.searchPalette(inner, "all", 1).items[0];
          if (emo) {{
            const n = Array.from(this.activeRaw).length;
            this.contextTail = Array.from(this.contextTail).slice(0, -n).join("") + emo;
            res.delete_back = n;
            res.insert += emo;
            this.paletteRecents = [emo, ...this.paletteRecents.filter((g) => g !== emo)].slice(0, 16);
            this.activeRaw = ""; this.activeTaps = []; this.candidates = []; this.justSwiped = null;
            return;
          }}
        }}
        if (this.activeRaw.startsWith(":") && !this.activeRaw.startsWith("::") && this.activeRaw.length > 1) {{
          const emo = this.emojiShortMap.get(this.activeRaw.slice(1).toLowerCase());
          if (emo) {{
            const n = Array.from(this.activeRaw).length;
            this.contextTail = Array.from(this.contextTail).slice(0, -n).join("") + emo;
            res.delete_back = n;
            res.insert += emo;
            this.paletteRecents = [emo, ...this.paletteRecents.filter((g) => g !== emo)].slice(0, 16);
            this.activeRaw = ""; this.activeTaps = []; this.candidates = []; this.justSwiped = null;
            return;
          }}
        }}
        if (!this.activeRaw) {{
          this.justSwiped = null;
          if (this.contextTail.endsWith(":")) {{
            this.activeRaw = "::";
            this.activeTaps.push([x, y], [x, y]);
            this.contextTail += ":";
            res.insert += ":";
            this.recomputeCandidates();
            return;
          }}
          if (!this.contextTail || /\\s$/.test(this.contextTail)) {{
            this.activeRaw += ":"; this.activeTaps.push([x, y]); this.contextTail += ":"; res.insert += ":";
            this.recomputeCandidates();
            return;
          }}
        }}
      }}

      if (this.activeRaw.startsWith("::") && /^[a-z0-9_+-]$/i.test(baseCh)) {{
        const ch = baseCh.toLowerCase();
        if (this.shift === "shift") {{ this.shift = "lower"; res.layout_changed = true; }}
        this.activeRaw += ch; this.activeTaps.push([x, y]); this.contextTail += ch; res.insert += ch;
        this.recomputeCandidates();
        return;
      }}

      if (/^[a-z]$/i.test(baseCh) && !fromSec) {{
        if (this.justSwiped) {{
          this.justSwiped = null;
          res.insert += " "; this.contextTail += " ";
          this.updateAutoShift();
        }}
        const outCh = this.shift === "lower" ? baseCh.toLowerCase() : baseCh.toUpperCase();
        if (!this.activeRaw) {{
          this.activeInitShift = this.shift !== "lower";
          this.activeAllCaps = this.shift === "caps";
        }} else if (this.shift !== "caps") this.activeAllCaps = false;
        this.activeRaw += outCh; this.activeTaps.push([x, y]); this.contextTail += outCh; res.insert += outCh;
        if (this.shift === "shift") {{ this.shift = "lower"; res.layout_changed = true; }}
        this.recomputeCandidates();
      }} else if (/^[a-z0-9'_]$/i.test(baseCh)) {{
        if (this.justSwiped && baseCh !== "'") {{
          this.justSwiped = null;
          res.insert += " "; this.contextTail += " ";
        }}
        this.activeRaw += baseCh; this.activeTaps.push([x, y]); this.contextTail += baseCh; res.insert += baseCh;
        this.recomputeCandidates();
      }} else {{
        if (this.justSwiped) {{
          this.justSwiped = null;
          res.insert += baseCh; this.contextTail += baseCh; this.candidates = [];
          return;
        }}
        const allowAuto = !this.isStructuredLiteralContext() && !fromSec && ".,?!;:".includes(baseCh);
        this.commitWithDelim(baseCh, allowAuto, res);
      }}
    }}

    onTap(xDown, yDown, drift, tsMs, isLongPress) {{
      const res = {{ delete_back: 0, insert: "", globe: false, layout_changed: false }};
      if (!Number.isFinite(xDown) || !Number.isFinite(yDown) || !Number.isFinite(drift) || (drift > 0.38 && !isLongPress)) return this.pack(res);
      const x = Math.min(Math.max(xDown, 0), 1), y = Math.min(Math.max(yDown, 0), 1);
      const key = this.nearestKey(x, y);

      if (isLongPress && key.secondary) {{
        this.lastUndo = null;
        this.handleChar(key.secondary, x, y, true, res);
        return this.pack(res);
      }}

      if (key.kind === "char") {{
        this.lastUndo = null;
        this.handleChar(key.lo, x, y, false, res);
      }} else if (key.kind === "space") {{
        if (this.justSwiped) {{
          this.justSwiped = null;
          res.insert = " "; this.contextTail += " ";
          this.lastSpaceMs = tsMs; this.updateAutoShift(); this.populateNextWords();
          return this.pack(res);
        }}
        if (!this.activeRaw && (tsMs - this.lastSpaceMs) <= 420 && this.contextTail.endsWith(" ") && this.contextTail.length >= 2) {{
          const prevCh = this.contextTail[this.contextTail.length - 2];
          if (/^[a-z0-9]$/i.test(prevCh)) {{
            this.contextTail = this.contextTail.slice(0, -1) + ". ";
            res.delete_back = 1; res.insert = ". ";
            this.shift = "shift"; res.layout_changed = true;
            this.lastSpaceMs = 0; this.lastUndo = null;
            this.populateNextWords();
            return this.pack(res);
          }}
        }}
        this.commitWithDelim(" ", true, res);
        this.lastSpaceMs = tsMs;
        if (this.symbolsMode) {{ this.symbolsMode = false; this.rebuildLayout(); res.layout_changed = true; }}
        this.updateAutoShift();
        this.populateNextWords();
      }} else if (key.kind === "return") {{
        this.justSwiped = null;
        this.commitWithDelim("\\n", true, res);
        this.shift = "shift"; res.layout_changed = true;
        this.populateNextWords();
      }} else if (key.kind === "backspace") {{
        if (this.justSwiped) {{
          const n = this.justSwiped.totalChars;
          this.justSwiped = null;
          this.contextTail = Array.from(this.contextTail).slice(0, -n).join("");
          res.delete_back = n; this.candidates = [];
          res.telemetry = {{ kind: "swipe_delete", deleted_chars: n }};
          this.updateAutoShift(); res.layout_changed = true;
          return this.pack(res);
        }}
        if (this.lastUndo) {{
          const u = this.lastUndo; this.lastUndo = null;
          const uLen = Array.from(u.committed).length;
          this.contextTail = Array.from(this.contextTail).slice(0, -uLen).join("");
          const delim = u.committed.slice(-1);
          res.delete_back = uLen;
          res.insert = u.orig + delim;
          this.contextTail += res.insert;
          const disp = (u.autoShifted && !/[A-Z]/.test(u.orig.slice(1))) ? u.orig.toLowerCase() : u.orig;
          this.insertWord(u.orig, disp, 1.2, true);
          this.prevWordLower = u.orig.toLowerCase();
          res.telemetry = {{ kind: "undo", restored: u.orig, rejected: u.committed.trim() }};
          return this.pack(res);
        }}
        if (this.activeRaw) {{
          this.activeRaw = Array.from(this.activeRaw).slice(0, -1).join("");
          this.activeTaps.pop();
          this.contextTail = Array.from(this.contextTail).slice(0, -1).join("");
          res.delete_back = 1;
          this.recomputeCandidates();
        }} else {{
          this.contextTail = Array.from(this.contextTail).slice(0, -1).join("");
          res.delete_back = 1;
        }}
        this.updateAutoShift();
        res.layout_changed = true;
      }} else if (key.kind === "shift") {{
        if (this.activeRaw && /[a-zA-Z]/.test(this.activeRaw)) {{
          const oldLen = Array.from(this.activeRaw).length;
          const [cycled, nextSh] = this.cycleWordCase(this.activeRaw);
          this.contextTail = Array.from(this.contextTail).slice(0, -oldLen).join("") + cycled;
          this.activeRaw = cycled;
          this.activeInitShift = nextSh !== "lower";
          this.activeAllCaps = nextSh === "caps";
          this.shift = "lower";
          res.delete_back = oldLen; res.insert = cycled; res.layout_changed = true;
          this.recomputeCandidates();
          return this.pack(res);
        }}
        if (this.justSwiped) {{
          const tChars = Array.from(this.contextTail);
          if (tChars.length >= this.justSwiped.wordChars) {{
            const curW = tChars.slice(-this.justSwiped.wordChars).join("");
            const [cycled, nextSh] = this.cycleWordCase(curW);
            this.contextTail = tChars.slice(0, -this.justSwiped.wordChars).join("") + cycled;
            const nLen = Array.from(cycled).length;
            const hadSp = this.justSwiped.totalChars > this.justSwiped.wordChars;
            this.justSwiped = {{ totalChars: nLen + (hadSp ? 1 : 0), wordChars: nLen }};
            res.delete_back = Array.from(curW).length; res.insert = cycled; res.layout_changed = true;
            this.candidates = this.candidates.map((c) => ({{
              ...c,
              text: nextSh === "lower" ? c.text.toLowerCase() : (nextSh === "caps" ? c.text.toUpperCase() : (c.text.charAt(0).toUpperCase() + c.text.slice(1).toLowerCase()))
            }}));
            return this.pack(res);
          }}
        }}
        const dbl = (tsMs - this.lastShiftMs) <= 350;
        if (this.shift === "lower") this.shift = "shift";
        else if (this.shift === "shift") this.shift = dbl ? "caps" : "lower";
        else this.shift = "lower";
        this.lastShiftMs = tsMs;
        res.layout_changed = true;
      }} else if (key.kind === "symbols") {{
        this.symbolsMode = !this.symbolsMode;
        this.rebuildLayout();
        res.layout_changed = true;
      }} else if (key.kind === "globe") {{
        res.globe = true;
      }}
      return this.pack(res);
    }}

    acceptCandidate(slot) {{
      const res = {{ delete_back: 0, insert: "", globe: false, layout_changed: false }};
      const c = this.candidates[slot];
      if (!c) return this.pack(res);
      if (this.justSwiped) {{
        const n = this.justSwiped.wordChars;
        this.justSwiped = null;
        this.contextTail = Array.from(this.contextTail).slice(0, -n).join("");
        res.delete_back = n;
        res.insert = c.text + " ";
        this.contextTail += res.insert;
        this.prev2WordLower = this.prevWordLower;
        this.prevWordLower = c.text.split(/\\s+/).pop().toLowerCase().replace(/[^a-z]/g, "");
        this.updateAutoShift();
        this.populateNextWords();
        return this.pack(res);
      }}
      if (!this.activeRaw && this.showingNextPreds) {{
        const needSp = this.contextTail.length > 0 && !/\\s$/.test(this.contextTail);
        res.insert = (needSp ? " " : "") + c.text + " ";
        this.contextTail += res.insert;
        this.recordPersonalTransition(this.prevWordLower, c.text);
        const nl = c.text.toLowerCase().replace(/[^a-z]/g, "");
        if (nl) {{ this.prev2WordLower = this.prevWordLower; this.prevWordLower = nl; }}
        this.updateAutoShift();
        this.populateNextWords();
        return this.pack(res);
      }}
      const oldLen = Array.from(this.activeRaw).length;
      res.delete_back = oldLen;
      this.contextTail = Array.from(this.contextTail).slice(0, -oldLen).join("");
      res.insert = c.text + " ";
      this.contextTail += res.insert;
      if (c.isLiteral) this.insertWord(c.text, c.text, 1.2, true);
      this.recordPersonalTransition(this.prevWordLower, c.text);
      const nl = c.text.split(/\\s+/).pop().toLowerCase().replace(/[^a-z]/g, "");
      if (nl) {{ this.prev2WordLower = this.prevWordLower; this.prevWordLower = nl; }}
      this.activeRaw = ""; this.activeTaps = []; this.lastUndo = null;
      this.updateAutoShift();
      this.populateNextWords();
      return this.pack(res);
    }}

    onBackspaceScrub(dxNorm) {{
      const res = {{ delete_back: 0, insert: "", globe: false, layout_changed: false }};
      if (!Number.isFinite(dxNorm) || dxNorm >= -0.06) return this.pack(res);
      this.justSwiped = null;
      const words = Math.min(32, Math.max(1, Math.floor((-dxNorm) / 0.11)));
      let del = 0;
      let tailChars = Array.from(this.contextTail);
      if (this.activeRaw) {{
        const n = Array.from(this.activeRaw).length;
        del += n;
        tailChars.splice(-n, n);
        this.activeRaw = ""; this.activeTaps = []; this.candidates = [];
      }}
      const rem = del > 0 ? Math.max(0, words - 1) : words;
      for (let i = 0; i < rem; i++) {{
        while (tailChars.length && /\\s/.test(tailChars[tailChars.length - 1])) {{ tailChars.pop(); del++; }}
        while (tailChars.length && !/\\s/.test(tailChars[tailChars.length - 1])) {{ tailChars.pop(); del++; }}
      }}
      this.contextTail = tailChars.join("");
      res.delete_back = Math.max(1, del);
      this.lastUndo = null;
      this.updateAutoShift();
      return this.pack(res);
    }}

    onSpacebarTrackpad(dxNorm) {{
      this.trackpadAccum += dxNorm;
      const unit = 0.024;
      const steps = Math.trunc(this.trackpadAccum / unit);
      if (steps !== 0) {{
        this.trackpadAccum -= steps * unit;
        this.activeRaw = ""; this.activeTaps = []; this.candidates = []; this.lastUndo = null; this.justSwiped = null;
      }}
      return steps;
    }}

    exportLayout() {{
      return {{
        show_number_row: this.showNumberRow,
        symbols_mode: this.symbolsMode,
        one_handed: this.oneHanded,
        word_count: this.words.length,
        shift: this.shift,
        keys: this.keys.map((k) => ({{
          kind: k.kind,
          label: this.shift === "lower" ? k.lo : k.hi,
          secondary: k.secondary,
          x: k.x, y: k.y, w: k.w, h: k.h
        }}))
      }};
    }}

    pack(res) {{
      let emojiMode = null;
      let emojiHint = null;
      if (this.activeRaw.startsWith(":")) {{
        const isDouble = this.activeRaw.startsWith("::");
        const cq = (isDouble ? this.activeRaw.slice(2) : this.activeRaw.slice(1)).replace(/^:+|:+$/g, "").toLowerCase();
        if (isDouble || cq.length > 0) {{
          emojiMode = {{
            active: true,
            raw: this.activeRaw,
            query: cq,
            matches: this.searchPaletteNamed(cq, 5),
          }};
        }}
      }} else if (this.candidates[0]) {{
        const topLow = this.candidates[0].text.toLowerCase();
        const hintG = this.wordEmojiMap.get(topLow);
        const hintSlot = hintG ? this.candidates.findIndex((c) => c.text === hintG) : -1;
        if (hintSlot >= 1) {{
          emojiHint = {{ slot: hintSlot, glyph: hintG, name: topLow }};
        }}
      }}
      return {{
        delete_back: res.delete_back,
        insert: res.insert,
        cursor_delta: res.cursor_delta || 0,
        globe: res.globe,
        layout_changed: res.layout_changed,
        shift: this.shift,
        active_word: this.activeRaw,
        swiped: !!this.justSwiped,
        auto_index: (this.justSwiped || (this.autocorrect && this.candidates[0] && this.candidates[0].autoOk)) ? 0 : -1,
        candidates: this.candidates.map((c) => c.text),
        emoji_mode: emojiMode,
        emoji_hint: emojiHint,
        telemetry: res.telemetry || null,
      }};
    }}
  }}

  global.LocalCrispEngine = LocalCrispEngine;
}})(typeof window !== "undefined" ? window : globalThis);
"""

out = pathlib.Path("/home/pi/.gemini/antigravity-cli/scratch/crispkey/web-testbed/crispkey_local_engine.js")
out.write_text(js)
print(f"Synced {out} ({len(js)} bytes)")

home_site = pathlib.Path("/home/pi/code/home/sites/crispkey")
if home_site.exists():
    import shutil
    web_dir = out.parent
    for fname in ("index.html", "app.js", "crispkey_local_engine.js", "manifest.json"):
        src = web_dir / fname
        if src.exists():
            shutil.copy2(src, home_site / fname)
    print(f"Published updated static assets to {home_site}")
