// CrispKey v3 — Personal Prompt Tuning Lab + Obvious Slack-Style Emoji HUD + 120Hz Touch/Swipe Harness

(() => {
  // 16 Real Prompts from Alec's Antigravity history (lightly cleaned up, keeping natural phrasing & slang)
  const USER_PROMPTS = [
    "the iphone keyboard is making me lose my mind, is there a better option?",
    "can you look around this raspberry pi and see my tailscale and website setup",
    "that would be ideal for tons of stuff",
    "oh i want it so if i do 🫡 then its emoji search like slack",
    "can you try to just fix it with a simple restart or smth",
    "you can research what other people are doing on bluesky for year wrapped things",
    "move everything into the cloud and keep pushing on it, i've never run out before",
    "can't reach the site btw it just doesn't connect, i did get home btw",
    "i'm sure i can vibe code a better keyboard like no problem",
    "working pretty well, don't need a number row, we can start tuning it now",
    "is there no better way to do this long term than a cookie",
    "can you fix the past few weeks of music syncing and the live backfill",
    "wow how did the pi go down for six hours and come back up working",
    "make me a list of top matched artists and give me youtube music links",
    "someone who barely listened should be different than someone who listened as much as me",
    "verify you actually pulled all the data and give me a list of mistakes"
  ];

  const decoder = new TextDecoder("utf-8");
  let wasm = null;
  let enginePtr = 0;
  let localEngine = null;

  let textBefore = "";
  let textAfter = "";
  let showNumberRow = false; // Default OFF per user preference!
  let autocorrectOn = true;
  let swipeOn = true;
  let showHitDots = true;
  let suiteEnabled = true;
  let promptIdx = 0;
  let oneHandedMode = 0;
  const themes = ["dark", "oled", "light", "cyber"];
  let themeIdx = 0;
  let layoutSnap = null;
  let currentEmojiMode = null;

  let firstTapTime = 0;
  let totalCharsTyped = 0;

  // Session Tuning & Telemetry Store
  const diag = {
    promptsDone: 0,
    wordsGraded: 0,
    wordsMatched: 0,
    saves: [],          // { raw, final, target }
    hijacks: [],        // { raw, final, target } — raw matched target, autocorrect broke it!
    missedTypos: [],    // { raw, final, target } — raw was typo, didn't heal to target
    misSwipes: [],      // { got, target, alts }
    undos: [],          // { restored, rejected }
    spacebarMisses: 0,  // 'c'/'v'/'b'/'n'/'m'/'.' hit between two valid words
    totalWpmSum: 0,
    wpmSamples: 0,
  };
  // Track per-word commit metadata within the current prompt
  let promptCommitLog = [];

  const statusEl = document.getElementById("engine-status");
  const perfEl = document.getElementById("perf-readout");
  const editorEl = document.getElementById("editor");
  const charCountEl = document.getElementById("char-count");
  const benchBannerEl = document.getElementById("bench-banner");
  const wrapEl = document.getElementById("kbd-canvas-wrap");
  const keysLayerEl = document.getElementById("keys-layer");
  const dotsLayerEl = document.getElementById("dots-layer");
  const swipeCanvas = document.getElementById("swipe-canvas");
  const sCtx = swipeCanvas.getContext("2d");
  const loupeEl = document.getElementById("loupe");
  const normalCandBar = document.getElementById("normal-cand-bar");
  const emojiHud = document.getElementById("emoji-hud");
  const ehudQueryPill = document.getElementById("ehud-query-pill");
  const ehudResults = document.getElementById("ehud-results");
  const candBtns = Array.from(normalCandBar.querySelectorAll(".cand-btn[data-slot]"));

  const promptCardEl = document.getElementById("prompt-card");
  const promptCounterEl = document.getElementById("prompt-counter");
  const promptWordsEl = document.getElementById("prompt-words");
  const promptToastEl = document.getElementById("prompt-toast");
  const diagPanelEl = document.getElementById("diag-panel");
  const diagBtnEl = document.getElementById("btn-diag");

  function normToken(w) {
    if (!w) return "";
    return w
      .toLowerCase()
      .replace(/[’‘]/g, "'")
      .replace(/^[.,?!;:"'()]+|[.,?!;:"'()]+$/g, "");
  }

  function tokensMatch(typedWord, targetWord) {
    if (!typedWord || !targetWord) return false;
    if (typedWord.trim() === targetWord.trim()) return true;
    const a = normToken(typedWord);
    const b = normToken(targetWord);
    if (a === b) return true;
    // Allow apostrophe-stripped match (e.g. "its" vs "it's" or "ive" vs "i've") as match
    if (a.replace(/'/g, "") === b.replace(/'/g, "")) return true;
    return false;
  }

  function renderPromptSuite() {
    promptCardEl.style.display = suiteEnabled ? "flex" : "none";
    if (!suiteEnabled) return;
    const targetStr = USER_PROMPTS[promptIdx];
    const targetWords = targetStr.split(/\s+/);
    const hasEmojiTarget = targetStr.includes("🫡");
    promptCounterEl.innerHTML = `<b>Prompt ${promptIdx + 1} / ${USER_PROMPTS.length}</b>${hasEmojiTarget ? " · <i>Tip: tap 😊:: or type ::salute for 🫡</i>" : ""}`;

    const fullTyped = textBefore + textAfter;
    const endsWithSpace = /\s$/.test(fullTyped);
    const rawTypedTokens = fullTyped.trim() ? fullTyped.trim().split(/\s+/) : [];
    const committedCount = endsWithSpace ? rawTypedTokens.length : Math.max(0, rawTypedTokens.length - 1);

    promptWordsEl.innerHTML = "";
    targetWords.forEach((tw, idx) => {
      const span = document.createElement("span");
      span.className = "pw";
      span.textContent = tw;
      if (idx < committedCount) {
        const got = rawTypedTokens[idx];
        const meta = promptCommitLog[idx];
        if (tokensMatch(got, tw)) {
          const wasSaved = meta && meta.did_autocorrect && !tokensMatch(meta.raw, tw);
          span.classList.add(wasSaved ? "saved" : "ok");
          if (wasSaved) span.title = `Saved "${meta.raw}" → "${got}"`;
        } else {
          span.classList.add("bad");
          span.title = `Got "${got}"`;
        }
      } else if (idx === committedCount) {
        span.classList.add("current");
      }
      promptWordsEl.appendChild(span);
    });
  }

  function recordWordTelemetry(tel) {
    if (!tel) return;
    if (tel.kind === "undo") {
      diag.undos.push({ restored: tel.restored, rejected: tel.rejected });
      updateDiagBadge();
      return;
    }
    if (tel.kind === "swipe_delete") {
      promptCommitLog.pop();
      return;
    }
    if (!suiteEnabled) return;

    const targetWords = USER_PROMPTS[promptIdx].split(/\s+/);
    const fullTyped = (textBefore + textAfter).trim();
    const typedTokens = fullTyped ? fullTyped.split(/\s+/) : [];
    const wordIdx = Math.max(0, typedTokens.length - 1);
    promptCommitLog[wordIdx] = tel;

    const targetW = targetWords[wordIdx];
    if (!targetW) return;

    diag.wordsGraded++;
    const matched = tokensMatch(tel.final, targetW);
    if (matched) {
      diag.wordsMatched++;
      if (tel.did_autocorrect && !tokensMatch(tel.raw, targetW)) {
        diag.saves.push({ raw: tel.raw, final: tel.final, target: targetW });
      }
    } else {
      if (tel.kind === "swipe") {
        diag.misSwipes.push({ got: tel.final, target: targetW, alts: (tel.alts || []).slice(0, 3) });
      } else if (tel.did_autocorrect && tokensMatch(tel.raw, targetW)) {
        diag.hijacks.push({ raw: tel.raw, final: tel.final, target: targetW });
      } else {
        // Check if they accidentally hit c/v/b/n/m/. instead of spacebar between two target words!
        const nextTarget = targetWords[wordIdx + 1];
        if (nextTarget && tel.raw && tel.raw.length >= 4) {
          const joined = normToken(targetW) + normToken(nextTarget);
          if (normToken(tel.raw).length >= joined.length) diag.spacebarMisses++;
        }
        diag.missedTypos.push({ raw: tel.raw, final: tel.final, target: targetW });
      }
    }
    updateDiagBadge();

    // Auto-advance when user finishes the final word of the prompt + trailing space!
    if (typedTokens.length >= targetWords.length && /\s$/.test(textBefore + textAfter)) {
      finishCurrentPrompt();
    }
  }

  function finishCurrentPrompt() {
    const mins = firstTapTime ? (performance.now() - firstTapTime) / 60000 : 0;
    const wpm = mins > 0.015 ? Math.round((totalCharsTyped / 5) / mins) : 0;
    if (wpm > 0) {
      diag.totalWpmSum += wpm;
      diag.wpmSamples++;
    }
    diag.promptsDone++;

    const targetWords = USER_PROMPTS[promptIdx].split(/\s+/);
    const typedTokens = (textBefore + textAfter).trim().split(/\s+/);
    let ok = 0;
    targetWords.forEach((tw, i) => { if (tokensMatch(typedTokens[i], tw)) ok++; });
    const acc = Math.round((ok / targetWords.length) * 100);
    promptToastEl.textContent = `✅ Prompt ${promptIdx + 1} complete: ${wpm} WPM · ${acc}% accuracy! Next prompt loaded.`;

    promptIdx = (promptIdx + 1) % USER_PROMPTS.length;
    clearComposerOnly();
    renderPromptSuite();
    updateDiagBadge();
    if (diagPanelEl.style.display === "flex") renderDiagPanel();
  }

  function updateDiagBadge() {
    const issues = diag.hijacks.length + diag.missedTypos.length + diag.misSwipes.length + diag.undos.length;
    diagBtnEl.textContent = `📊 Diagnostics (${issues} off · ${diag.saves.length} ✨)`;
    if (diagPanelEl.style.display === "flex") renderDiagPanel();
  }

  function getTopThumbShifts() {
    if (!localEngine || !localEngine.exportCalibration) return [];
    const cal = localEngine.exportCalibration();
    return cal.keys
      .filter((k) => k.n >= 2)
      .map((k) => ({ ...k, mag: Math.hypot(k.dx, k.dy) }))
      .sort((a, b) => b.mag - a.mag)
      .slice(0, 6);
  }

  function buildTuningReportText() {
    const avgWpm = diag.wpmSamples ? Math.round(diag.totalWpmSum / diag.wpmSamples) : 0;
    const acc = diag.wordsGraded ? ((diag.wordsMatched / diag.wordsGraded) * 100).toFixed(1) : "100.0";
    const shifts = getTopThumbShifts()
      .map((k) => `${k.ch.toUpperCase()}(dx:${(k.dx * 100).toFixed(1)}%, dy:${(k.dy * 100).toFixed(1)}%, n=${k.n})`)
      .join(", ");
    return [
      `=== CrispKey iPhone Tuning Report ===`,
      `Prompts: ${diag.promptsDone} done | Words: ${diag.wordsMatched}/${diag.wordsGraded} (${acc}%) | Avg WPM: ${avgWpm}`,
      `Autocorrect Saves (${diag.saves.length}): ${diag.saves.slice(-10).map((s) => `${s.raw}->${s.final}`).join(", ") || "none"}`,
      `Bad Autocorrects / Hijacks (${diag.hijacks.length}): ${diag.hijacks.map((h) => `${h.raw}->${h.final} (wanted ${h.target})`).join(", ") || "none"}`,
      `1-Tap Backspace Undos (${diag.undos.length}): ${diag.undos.map((u) => `rejected ${u.rejected} for ${u.restored}`).join(", ") || "none"}`,
      `Missed Typos (${diag.missedTypos.length}): ${diag.missedTypos.slice(-12).map((m) => `typed ${m.raw}->${m.final} (wanted ${m.target})`).join(", ") || "none"}`,
      `Mis-Swipes (${diag.misSwipes.length}): ${diag.misSwipes.map((s) => `got ${s.got} (wanted ${s.target}, alts:${s.alts.join("/")})`).join(", ") || "none"}`,
      `Spacebar Misses: ${diag.spacebarMisses}`,
      `Top Thumb Key Offsets: ${shifts || "need more taps"}`
    ].join("\n");
  }

  function renderDiagPanel() {
    const avgWpm = diag.wpmSamples ? Math.round(diag.totalWpmSum / diag.wpmSamples) : 0;
    const acc = diag.wordsGraded ? Math.round((diag.wordsMatched / diag.wordsGraded) * 100) : 100;
    document.getElementById("diag-stats").innerHTML = `
      <div class="diag-stat"><b>${acc}% (${diag.wordsMatched}/${diag.wordsGraded})</b><span>Word Accuracy</span></div>
      <div class="diag-stat"><b>${avgWpm} WPM</b><span>Avg Speed (${diag.promptsDone} prompts)</span></div>
      <div class="diag-stat"><b>${diag.saves.length} ✨ / ${diag.hijacks.length + diag.undos.length} ⚠️</b><span>Saves vs Hijacks</span></div>
    `;
    const shifts = getTopThumbShifts()
      .map((k) => `<code>${k.ch.toUpperCase()}</code>: ${k.dx >= 0 ? "+" : ""}${(k.dx * 100).toFixed(1)}% x, ${k.dy >= 0 ? "+" : ""}${(k.dy * 100).toFixed(1)}% y`)
      .join(" · ");
    document.getElementById("diag-details").innerHTML = `
      <div><b>✨ Recent Saves:</b> ${diag.saves.slice(-6).map((s) => `${s.raw}→${s.final}`).join(", ") || "none yet"}</div>
      <div><b>⚠️ Unwanted Autocorrects / Undos:</b> ${
        [...diag.hijacks.map((h) => `${h.raw}→${h.final}`), ...diag.undos.map((u) => `undid ${u.rejected}→${u.restored}`)].join(", ") || "0 (clean!)"
      }</div>
      <div><b>❌ Missed Typos / Mis-Swipes:</b> ${
        [...diag.missedTypos.slice(-6).map((m) => `${m.raw} (wanted ${m.target})`), ...diag.misSwipes.slice(-4).map((s) => `swiped ${s.got} (wanted ${s.target})`)].join(", ") || "0 (clean!)"
      }</div>
      <div><b>🎯 Your Learned Thumb Drift:</b> ${shifts || "type a few words to measure per-key bias"}</div>
    `;
  }

  function resizeSwipeCanvas() {
    const rect = wrapEl.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    swipeCanvas.width = Math.max(1, Math.floor(rect.width * dpr));
    swipeCanvas.height = Math.max(1, Math.floor(rect.height * dpr));
    sCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }
  window.addEventListener("resize", resizeSwipeCanvas);

  function drawSwipeRibbon(pointsPx, alpha = 1.0) {
    const rect = wrapEl.getBoundingClientRect();
    sCtx.clearRect(0, 0, rect.width, rect.height);
    if (!pointsPx || pointsPx.length < 2) return;
    const tail = pointsPx.slice(-38);
    const ribbonCol = getComputedStyle(document.body).getPropertyValue("--ribbon").trim() || "#38bdf8";

    sCtx.save();
    sCtx.globalAlpha = alpha;
    sCtx.lineCap = "round";
    sCtx.lineJoin = "round";
    for (let i = 1; i < tail.length; i++) {
      const frac = i / tail.length;
      sCtx.beginPath();
      sCtx.moveTo(tail[i - 1][0], tail[i - 1][1]);
      sCtx.lineTo(tail[i][0], tail[i][1]);
      sCtx.strokeStyle = ribbonCol;
      sCtx.lineWidth = 1.5 + frac * 5.5;
      sCtx.stroke();
    }
    sCtx.restore();
  }

  function fadeClearSwipeRibbon(pointsPx) {
    let a = 0.85;
    const step = () => {
      a -= 0.14;
      if (a <= 0) {
        const rect = wrapEl.getBoundingClientRect();
        sCtx.clearRect(0, 0, rect.width, rect.height);
        return;
      }
      drawSwipeRibbon(pointsPx, a);
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  function readRustJson() {
    const ptr = wasm.crisp_engine_response_ptr(enginePtr);
    const len = wasm.crisp_engine_response_len(enginePtr);
    if (!ptr || !len) return null;
    return JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, ptr, len)));
  }

  function setOneHandedMode(mode) {
    oneHandedMode = mode;
    const labels = ["Full", "Left", "Right"];
    const btn = document.getElementById("btn-hand");
    btn.textContent = `One-Hand: ${labels[mode]}`;
    btn.classList.toggle("active", mode !== 0);
    if (wasm) wasm.crisp_engine_set_one_handed(enginePtr, mode);
    else if (localEngine) localEngine.setOneHanded(mode);
    refreshLayout();
  }

  function updateSpacebarEmojiCue() {
    const spaceEl = keysLayerEl.querySelector('[data-kind="space"]');
    if (!spaceEl) return;
    if (currentEmojiMode && currentEmojiMode.active) {
      const topHit = currentEmojiMode.matches && currentEmojiMode.matches[0];
      spaceEl.classList.add("emoji-space-cue");
      if (currentEmojiMode.query && topHit) {
        spaceEl.textContent = `space → ${topHit.glyph} :${topHit.name}:`;
      } else {
        spaceEl.textContent = "type emoji name (e.g. salute, fire, table)…";
      }
    } else {
      spaceEl.classList.remove("emoji-space-cue");
      spaceEl.textContent = "";
    }
  }

  function syncViewportHeight() {
    const probe = document.getElementById("safe-probe");
    const cs = probe ? window.getComputedStyle(probe) : null;
    const sat = cs ? (parseFloat(cs.paddingTop) || 0) : 0;
    const sab = cs ? (parseFloat(cs.paddingBottom) || 0) : 0;

    const isPortrait = window.innerWidth < window.innerHeight;
    const screenH = isPortrait
      ? Math.max(window.screen.width || 0, window.screen.height || 0)
      : Math.min(window.screen.width || 0, window.screen.height || 0);
    const isStandalone = window.navigator.standalone === true ||
      (window.matchMedia && window.matchMedia("(display-mode: standalone)").matches);

    let appH = window.visualViewport ? window.visualViewport.height : window.innerHeight;
    // Fix iOS WebKit standalone bug where 100dvh / innerHeight subtracts safe-area-inset-top (~59-62pt)
    if ((isStandalone || sat >= 35) && screenH > appH && (screenH - appH) <= 96) {
      appH = screenH;
    }
    const root = document.documentElement;
    root.style.setProperty("--app-h", `${Math.round(appH)}px`);

    // Match Apple UIKeyboard height by iPhone width class:
    // Pro Max / Plus (>= 425pt wide) = 227pt 4-row canvas; standard iPhone (375-402pt) = 216pt 4-row canvas
    const isMaxPhone = !isPortrait || window.innerWidth >= 425;
    root.style.setProperty("--ios-kbd-rows-h", isMaxPhone ? "227px" : "216px");
    root.style.setProperty("--ios-kbd-numrows-h", isMaxPhone ? "271px" : "258px");

    // Full 75pt iOS bottom chin (41pt controls + 34pt Home Indicator) when full-screen / standalone;
    // compact 40pt chin if Safari's own bottom URL toolbar already sits below the viewport.
    const fullScreenBottom = isStandalone || sat >= 35 || sab >= 20;
    root.style.setProperty("--ios-chin-h", fullScreenBottom ? "75px" : "40px");
    root.style.setProperty("--ios-chin-pb", fullScreenBottom ? `${Math.max(34, Math.round(sab))}px` : "4px");
  }
  window.addEventListener("resize", syncViewportHeight);
  if (window.visualViewport) window.visualViewport.addEventListener("resize", syncViewportHeight);

  function refreshLayout() {
    if (wasm) {
      wasm.crisp_engine_export_layout_json(enginePtr);
      layoutSnap = readRustJson();
    } else if (localEngine) {
      layoutSnap = localEngine.exportLayout();
    }
    if (!layoutSnap) return;

    wrapEl.classList.toggle("with-numrow", layoutSnap.show_number_row);
    resizeSwipeCanvas();
    keysLayerEl.innerHTML = "";

    if (layoutSnap.one_handed === 1 || layoutSnap.one_handed === 2) {
      const exp = document.createElement("div");
      exp.className = "gutter-expand";
      exp.style.left = layoutSnap.one_handed === 1 ? "84%" : "2%";
      exp.style.width = "14%";
      exp.textContent = layoutSnap.one_handed === 1 ? "›" : "‹";
      exp.addEventListener("touchstart", (e) => { e.stopPropagation(); e.preventDefault(); setOneHandedMode(0); });
      exp.addEventListener("click", (e) => { e.stopPropagation(); setOneHandedMode(0); });
      keysLayerEl.appendChild(exp);
    }

    for (const k of layoutSnap.keys) {
      const div = document.createElement("div");
      const isSpecial = k.kind !== "char" && k.kind !== "space";
      const isShiftOn = k.kind === "shift" && (layoutSnap.shift === "shift" || layoutSnap.shift === "caps");
      div.className = "keycap" + (isSpecial ? " special" : "") + (isShiftOn ? " shift-on" : "");
      div.dataset.kind = k.kind;
      div.style.left = `${k.x * 100}%`;
      div.style.top = `${k.y * 100}%`;
      div.style.width = `${k.w * 100}%`;
      div.style.height = `${k.h * 100}%`;

      let title = k.label;
      if (k.kind === "shift") title = layoutSnap.shift === "caps" ? "⇪" : "⇧";
      else if (k.kind === "backspace") title = "⌫";
      else if (k.kind === "symbols") title = layoutSnap.symbols_mode ? "ABC" : "123";
      else if (k.kind === "globe") title = "🌐";
      else if (k.kind === "space") title = "";
      else if (k.kind === "return") title = "⏎";

      div.textContent = title;
      if (k.secondary && k.kind === "char") {
        const sub = document.createElement("span");
        sub.className = "sec";
        sub.textContent = k.secondary;
        div.appendChild(sub);
      }
      keysLayerEl.appendChild(div);
    }
    updateSpacebarEmojiCue();
  }

  function renderEditor() {
    const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    editorEl.innerHTML = `${esc(textBefore)}<span class="caret"></span>${esc(textAfter)}`;
    const totalLen = Array.from(textBefore).length + Array.from(textAfter).length;
    charCountEl.textContent = `${totalLen} ch`;
    renderPromptSuite();
  }

  function updateCandidateAndEmojiBars(payload) {
    const cands = (payload && payload.candidates) || [];
    const autoIdx = payload ? payload.auto_index : -1;
    currentEmojiMode = (payload && payload.emoji_mode) || null;
    const emojiHint = (payload && payload.emoji_hint) || null;

    if (currentEmojiMode && currentEmojiMode.active) {
      normalCandBar.style.display = "none";
      emojiHud.style.display = "flex";
      ehudQueryPill.textContent = currentEmojiMode.query
        ? `🔍 ::${currentEmojiMode.query}`
        : `🔍 :: type emoji…`;

      ehudResults.innerHTML = "";
      const matches = currentEmojiMode.matches || [];
      matches.forEach((m, idx) => {
        const chip = document.createElement("button");
        chip.className = "ehud-chip" + (idx === 0 && currentEmojiMode.query ? " top-hit" : "");
        chip.innerHTML = idx === 0
          ? `<span>${m.glyph}</span><span class="ename">:${m.name}:${currentEmojiMode.query ? " ↵" : ""}</span>`
          : `<span>${m.glyph}</span>`;
        chip.addEventListener("click", () => {
          if (!localEngine) return;
          const t0 = performance.now();
          // Replace the entire active `::query` token with `glyph + " "`
          const oldN = Array.from(localEngine.activeRaw).length;
          localEngine.contextTail = Array.from(localEngine.contextTail).slice(0, -oldN).join("");
          localEngine.activeRaw = "";
          localEngine.activeTaps = [];
          const p = localEngine.insertPaletteItem(m.glyph + " ");
          p.delete_back = oldN;
          p.telemetry = { kind: "tap", raw: currentEmojiMode.raw, final: m.glyph, did_autocorrect: true };
          applyPayload(p, performance.now() - t0, "emoji");
        });
        ehudResults.appendChild(chip);
      });
    } else {
      emojiHud.style.display = "none";
      normalCandBar.style.display = "grid";
      candBtns.forEach((btn, i) => {
        btn.classList.remove("emoji-hint-pill", "primary-auto");
        if (i < cands.length) {
          if (emojiHint && emojiHint.slot === i) {
            btn.innerHTML = `${emojiHint.glyph} <span style="font-size:11.5px;opacity:0.85;">:${emojiHint.name}:</span>`;
            btn.classList.add("emoji-hint-pill");
          } else {
            btn.textContent = cands[i];
            btn.classList.toggle("primary-auto", i === autoIdx);
          }
          btn.disabled = false;
        } else {
          btn.textContent = "";
          btn.disabled = true;
        }
      });
    }
    updateSpacebarEmojiCue();
  }

  function applyPayload(payload, elapsedMs, modeLabel = "tap") {
    if (!payload) return;
    if (payload.delete_back > 0) {
      const chars = Array.from(textBefore);
      chars.splice(Math.max(0, chars.length - payload.delete_back), payload.delete_back);
      textBefore = chars.join("");
    }
    if (payload.insert) {
      textBefore += payload.insert;
      if (!firstTapTime) firstTapTime = performance.now();
      totalCharsTyped += Array.from(payload.insert).length;
    }
    if (payload.cursor_delta) {
      const all = Array.from(textBefore + textAfter);
      const cur = Array.from(textBefore).length;
      const nxt = Math.min(Math.max(0, cur + payload.cursor_delta), all.length);
      textBefore = all.slice(0, nxt).join("");
      textAfter = all.slice(nxt).join("");
    }
    if (payload.layout_changed) refreshLayout();
    if (payload.telemetry) recordWordTelemetry(payload.telemetry);
    renderEditor();
    updateCandidateAndEmojiBars(payload);
    renderCalibrationCentroids();

    if (localEngine && payload.insert && payload.insert.endsWith(" ")) {
      try { localStorage.setItem("crispkey_personal_lm_v3_1", localEngine.exportPersonalLM()); } catch (_) {}
    }

    const us = Math.max(1, Math.round(elapsedMs * 1000));
    const mins = firstTapTime ? (performance.now() - firstTapTime) / 60000 : 0;
    const wpm = mins > 0.02 ? Math.round((totalCharsTyped / 5) / mins) : 0;
    perfEl.textContent = `${us} µs/${modeLabel} · ${wpm} WPM`;
  }

  function renderCalibrationCentroids() {
    document.querySelectorAll(".calib-dot").forEach((el) => el.remove());
    if (!showHitDots || !layoutSnap) return;
    let cal = null;
    if (localEngine && localEngine.exportCalibration) cal = localEngine.exportCalibration();
    if (!cal || !cal.keys) return;
    for (const item of cal.keys) {
      if (item.n < 1) continue;
      const k = layoutSnap.keys.find((x) => x.kind === "char" && x.label.toLowerCase() === item.ch);
      if (!k) continue;
      const dot = document.createElement("div");
      dot.className = "calib-dot";
      dot.style.left = `${(k.x + k.w * 0.5 + item.dx) * 100}%`;
      dot.style.top = `${(k.y + k.h * 0.5 + item.dy) * 100}%`;
      dotsLayerEl.appendChild(dot);
    }
  }

  function nearestKey(xN, yN) {
    if (!layoutSnap) return null;
    let best = null, bestD = Infinity;
    for (const k of layoutSnap.keys) {
      const cx = Math.min(Math.max(xN, k.x), k.x + k.w);
      const cy = Math.min(Math.max(yN, k.y), k.y + k.h);
      const d = (xN - cx) ** 2 + (yN - cy) ** 2;
      if (d < bestD) { bestD = d; best = k; }
    }
    return best;
  }

  function recordHitDot(xN, yN) {
    if (!showHitDots) return;
    const dot = document.createElement("div");
    dot.className = "tap-dot";
    dot.style.left = `${xN * 100}%`;
    dot.style.top = `${yN * 100}%`;
    dotsLayerEl.appendChild(dot);
    while (dotsLayerEl.children.length > 22) dotsLayerEl.removeChild(dotsLayerEl.firstChild);
  }

  function showLoupe(key) {
    if (!key || key.kind !== "char") { loupeEl.style.display = "none"; return; }
    const rect = wrapEl.getBoundingClientRect();
    const kw = Math.max(key.w * rect.width * 1.25, 44);
    const lx = (key.x + key.w * 0.5) * rect.width - kw * 0.5;
    const ly = Math.max(0, key.y * rect.height - 58);
    loupeEl.style.width = `${kw}px`;
    loupeEl.style.left = `${lx}px`;
    loupeEl.style.top = `${ly}px`;
    loupeEl.textContent = key.label;
    loupeEl.style.display = "flex";
  }

  const activeTouches = new Map();

  function commitTap(st, endClientX, endClientY, isLongPress) {
    if (!wasm && !localEngine) return;
    const rect = wrapEl.getBoundingClientRect();
    const xDown = (st.downX - rect.left) / rect.width;
    const yDown = (st.downY - rect.top) / rect.height;
    const drift = Math.hypot((endClientX - st.downX) / rect.width, (endClientY - st.downY) / rect.height);

    if (st.key && st.key.kind === "char") recordHitDot(xDown, yDown);

    const t0 = performance.now();
    const payload = localEngine.onTap(xDown, yDown, drift, Math.round(st.downMs), isLongPress);
    applyPayload(payload, performance.now() - t0, "tap");
  }

  function commitSwipe(normPts, tsMs) {
    const t0 = performance.now();
    const payload = localEngine.onSwipe(normPts, Math.round(tsMs));
    applyPayload(payload, performance.now() - t0, "swipe");
  }

  function onPointerDown(id, clientX, clientY) {
    const rect = wrapEl.getBoundingClientRect();
    const xN = (clientX - rect.left) / rect.width;
    const yN = (clientY - rect.top) / rect.height;
    const key = nearestKey(xN, yN);

    for (const [oldId, oldSt] of activeTouches.entries()) {
      if (oldSt.isSymbolsHold && key && key.kind === "char") {
        // Chorded 123 + symbol tap (left thumb holding 123, right thumb taps punctuation)
        oldSt.chordedSymbol = true;
        continue;
      }
      if (!oldSt.isSwiping && !oldSt.didLongPress && !oldSt.isTrackpad && !oldSt.isScrub && !oldSt.didRepeatBk &&
          !oldSt.isSymbolsHold && oldSt.key && (oldSt.key.kind === "char" || oldSt.key.kind === "space")) {
        clearTimeout(oldSt.timer);
        clearInterval(oldSt.repInterval);
        commitTap(oldSt, oldSt.lastX, oldSt.lastY, false);
        activeTouches.delete(oldId);
      }
    }

    const st = {
      downX: clientX, downY: clientY,
      lastX: clientX, lastY: clientY,
      downMs: performance.now(),
      key,
      pxPath: [[clientX - rect.left, clientY - rect.top]],
      normPath: [[xN, yN]],
      cumArc: 0,
      isSwiping: false,
      didLongPress: false,
      isTrackpad: false,
      isScrub: false,
      didRepeatBk: false,
      isSymbolsHold: false,
      wasAlphaBeforeDown: false,
      chordedSymbol: false,
      repCount: 0,
      timer: null,
      repInterval: null,
    };

    // Native iOS instant `123` toggle on touchstart + hold-and-slide / chorded punctuation support!
    if (key && key.kind === "symbols" && localEngine) {
      st.isSymbolsHold = true;
      st.wasAlphaBeforeDown = !(layoutSnap && layoutSnap.symbols_mode);
      const t0 = performance.now();
      const p = localEngine.onTap(key.x + key.w * 0.5, key.y + key.h * 0.5, 0, Math.round(st.downMs), false);
      applyPayload(p, performance.now() - t0, "123");
      activeTouches.set(id, st);
      return;
    }

    if (key && key.kind === "backspace") {
      st.timer = setTimeout(() => {
        if (st.isScrub) return;
        st.didRepeatBk = true;
        const doBk = (wordMode) => {
          const t0 = performance.now();
          const p = wordMode
            ? localEngine.onBackspaceScrub(-0.13)
            : localEngine.onTap(key.x + key.w * 0.5, key.y + key.h * 0.5, 0, Math.round(performance.now()), false);
          applyPayload(p, performance.now() - t0, "bksp");
        };
        doBk(false);
        st.repInterval = setInterval(() => {
          st.repCount++;
          doBk(st.repCount > 10);
        }, 80);
      }, 360);
    } else {
      st.timer = setTimeout(() => {
        if (!st.isSwiping && !st.isTrackpad && !st.isScrub) {
          st.didLongPress = true;
          loupeEl.style.display = "none";
          commitTap(st, st.downX, st.downY, true);
        }
      }, 260);
    }

    activeTouches.set(id, st);
    showLoupe(key);
  }

  function onPointerMove(id, clientX, clientY) {
    const st = activeTouches.get(id);
    if (!st || !localEngine) return;
    const rect = wrapEl.getBoundingClientRect();
    const totalDxNorm = (clientX - st.downX) / rect.width;
    const stepDxNorm = (clientX - st.lastX) / rect.width;
    const stepDyNorm = (clientY - st.lastY) / rect.height;
    st.cumArc += Math.hypot(stepDxNorm, stepDyNorm);

    const px = clientX - rect.left, py = clientY - rect.top;
    st.pxPath.push([px, py]);
    st.normPath.push([Math.min(1, Math.max(0, px / rect.width)), Math.min(1, Math.max(0, py / rect.height))]);

    if (st.isSymbolsHold) {
      const hoverKey = nearestKey(px / rect.width, py / rect.height);
      if (hoverKey && hoverKey.kind === "char") showLoupe(hoverKey);
      else loupeEl.style.display = "none";
    } else if (st.key && st.key.kind === "space" && Math.abs(totalDxNorm) > 0.03) {
      clearTimeout(st.timer);
      st.isTrackpad = true;
      const steps = localEngine.onSpacebarTrackpad(stepDxNorm);
      if (steps !== 0) {
        const all = Array.from(textBefore + textAfter);
        const curPos = Array.from(textBefore).length;
        const nextPos = Math.min(Math.max(0, curPos + steps), all.length);
        textBefore = all.slice(0, nextPos).join("");
        textAfter = all.slice(nextPos).join("");
        renderEditor();
        updateCandidateAndEmojiBars({ candidates: [], auto_index: -1 });
      }
    } else if (st.key && st.key.kind === "backspace" && totalDxNorm < -0.06) {
      clearTimeout(st.timer);
      clearInterval(st.repInterval);
      st.isScrub = true;
    } else if (swipeOn && !currentEmojiMode && activeTouches.size === 1 && st.key && st.key.kind === "char" &&
               !(layoutSnap && layoutSnap.symbols_mode) && st.cumArc >= 0.22) {
      clearTimeout(st.timer);
      st.isSwiping = true;
      loupeEl.style.display = "none";
      drawSwipeRibbon(st.pxPath, 1.0);
    }

    st.lastX = clientX;
    st.lastY = clientY;
  }

  function onPointerUp(id, clientX, clientY) {
    loupeEl.style.display = "none";
    const st = activeTouches.get(id);
    if (!st) return;
    activeTouches.delete(id);
    clearTimeout(st.timer);
    clearInterval(st.repInterval);

    if (st.isSymbolsHold) {
      const rect = wrapEl.getBoundingClientRect();
      const xUp = (clientX - rect.left) / rect.width;
      const yUp = (clientY - rect.top) / rect.height;
      const upKey = nearestKey(xUp, yUp);
      if (st.wasAlphaBeforeDown && upKey && upKey.kind === "char") {
        // Hold-123-and-slide onto symbol -> commit symbol and auto-return to ABC!
        const t0 = performance.now();
        const p1 = localEngine.onTap(upKey.x + upKey.w * 0.5, upKey.y + upKey.h * 0.5, 0, Math.round(performance.now()), false);
        applyPayload(p1, performance.now() - t0, "123-slide");
        if (layoutSnap && layoutSnap.symbols_mode) {
          const symBtn = layoutSnap.keys.find((k) => k.kind === "symbols");
          if (symBtn) {
            const p2 = localEngine.onTap(symBtn.x + symBtn.w * 0.5, symBtn.y + symBtn.h * 0.5, 0, Math.round(performance.now()), false);
            applyPayload(p2, 0, "abc");
          }
        }
      } else if (st.wasAlphaBeforeDown && st.chordedSymbol && layoutSnap && layoutSnap.symbols_mode) {
        // Chorded 123 release -> return to ABC!
        const symBtn = layoutSnap.keys.find((k) => k.kind === "symbols");
        if (symBtn) {
          const p2 = localEngine.onTap(symBtn.x + symBtn.w * 0.5, symBtn.y + symBtn.h * 0.5, 0, Math.round(performance.now()), false);
          applyPayload(p2, 0, "abc");
        }
      }
      return;
    }

    if (st.isSwiping) {
      fadeClearSwipeRibbon(st.pxPath);
      commitSwipe(st.normPath, performance.now());
      return;
    }
    if (st.didLongPress || st.isTrackpad || st.didRepeatBk) return;
    if (st.isScrub) {
      const rect = wrapEl.getBoundingClientRect();
      const totalDxNorm = (clientX - st.downX) / rect.width;
      const t0 = performance.now();
      applyPayload(localEngine.onBackspaceScrub(totalDxNorm), performance.now() - t0, "scrub");
      return;
    }
    commitTap(st, clientX, clientY, false);
  }

  wrapEl.addEventListener("touchstart", (e) => {
    if (e.target.closest("#palette-overlay") || e.target.classList.contains("gutter-expand")) return;
    e.preventDefault();
    for (const t of e.changedTouches) onPointerDown(t.identifier, t.clientX, t.clientY);
  }, { passive: false });
  wrapEl.addEventListener("touchmove", (e) => {
    if (e.target.closest("#palette-overlay")) return;
    e.preventDefault();
    for (const t of e.changedTouches) onPointerMove(t.identifier, t.clientX, t.clientY);
  }, { passive: false });
  wrapEl.addEventListener("touchend", (e) => {
    if (e.target.closest("#palette-overlay")) return;
    e.preventDefault();
    for (const t of e.changedTouches) onPointerUp(t.identifier, t.clientX, t.clientY);
  }, { passive: false });
  wrapEl.addEventListener("touchcancel", (e) => {
    loupeEl.style.display = "none";
    for (const t of e.changedTouches) {
      const st = activeTouches.get(t.identifier);
      if (st) { clearTimeout(st.timer); clearInterval(st.repInterval); }
      activeTouches.delete(t.identifier);
    }
  });

  let mouseDown = false;
  wrapEl.addEventListener("mousedown", (e) => {
    if (e.target.closest("#palette-overlay") || e.target.classList.contains("gutter-expand")) return;
    mouseDown = true; onPointerDown("mouse", e.clientX, e.clientY);
  });
  window.addEventListener("mousemove", (e) => { if (mouseDown) onPointerMove("mouse", e.clientX, e.clientY); });
  window.addEventListener("mouseup", (e) => { if (mouseDown) { mouseDown = false; onPointerUp("mouse", e.clientX, e.clientY); } });

  candBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!localEngine) return;
      const slot = Number(btn.dataset.slot);
      const t0 = performance.now();
      applyPayload(localEngine.acceptCandidate(slot), performance.now() - t0, "chip");
    });
  });

  // 1-Tap Inline Emoji Search Triggers (both bottom-left native iOS `😊` chin icon & bottom-right `:: search` pill!)
  const triggerEmojiSearch = () => {
    if (!localEngine) return;
    const t0 = performance.now();
    applyPayload(localEngine.startInlineEmojiSearch(), performance.now() - t0, "::");
  };
  document.getElementById("btn-emoji-trigger").addEventListener("click", triggerEmojiSearch);
  const chinEmojiBtn = document.getElementById("btn-chin-emoji");
  if (chinEmojiBtn) chinEmojiBtn.addEventListener("click", triggerEmojiSearch);
  document.getElementById("ehud-cancel").addEventListener("click", () => {
    if (!localEngine) return;
    const t0 = performance.now();
    if (localEngine.activeRaw.startsWith(":")) {
      const n = Array.from(localEngine.activeRaw).length;
      localEngine.contextTail = Array.from(localEngine.contextTail).slice(0, -n).join("");
      localEngine.activeRaw = "";
      localEngine.activeTaps = [];
      localEngine.populateNextWords();
      applyPayload({ delete_back: n, insert: "", candidates: localEngine.candidates.map((c) => c.text), auto_index: -1 }, performance.now() - t0, "cancel");
    }
  });

  // Full Visual Grid Drawer (`▦ Grid` button — zero native <input> so Apple keyboard never intrudes!)
  const palOverlay = document.getElementById("palette-overlay");
  const palGrid = document.getElementById("pal-grid");
  let activePalCat = "all";

  function renderPalette() {
    if (!localEngine) return;
    const resp = localEngine.searchPalette("", activePalCat === "clipboard" ? "all" : activePalCat, 96);
    const list = activePalCat === "clipboard" ? resp.clipboard : resp.items;
    palGrid.classList.toggle("wide-cols", activePalCat === "kaomoji" || activePalCat === "clipboard");
    palGrid.innerHTML = "";
    if (!list.length) {
      const empty = document.createElement("div");
      empty.style.gridColumn = "1 / -1";
      empty.style.color = "var(--muted)";
      empty.style.fontSize = "12px";
      empty.style.padding = "10px";
      empty.textContent = "Clipboard ring is empty — tap Copy above to save clips.";
      palGrid.appendChild(empty);
      return;
    }
    for (const item of list) {
      const b = document.createElement("button");
      b.className = "pal-item";
      b.textContent = item;
      b.addEventListener("click", () => {
        const t0 = performance.now();
        let oldN = 0;
        if (localEngine.activeRaw.startsWith(":")) {
          oldN = Array.from(localEngine.activeRaw).length;
          localEngine.contextTail = Array.from(localEngine.contextTail).slice(0, -oldN).join("");
          localEngine.activeRaw = ""; localEngine.activeTaps = [];
        }
        const p = localEngine.insertPaletteItem(item);
        p.delete_back = oldN;
        palOverlay.style.display = "none";
        applyPayload(p, performance.now() - t0, "glyph");
      });
      palGrid.appendChild(b);
    }
  }
  document.getElementById("ehud-open-grid").addEventListener("click", () => {
    palOverlay.style.display = "flex";
    renderPalette();
  });
  document.getElementById("pal-close").addEventListener("click", () => {
    palOverlay.style.display = "none";
  });
  document.querySelectorAll("[data-pcat]").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("[data-pcat]").forEach((x) => x.classList.remove("active"));
      btn.classList.add("active");
      activePalCat = btn.dataset.pcat;
      renderPalette();
    });
  });

  // Top Controls
  document.getElementById("btn-suite").addEventListener("click", (e) => {
    suiteEnabled = !suiteEnabled;
    e.currentTarget.classList.toggle("active", suiteEnabled);
    e.currentTarget.textContent = `🎯 Prompt Suite: ${suiteEnabled ? "ON" : "OFF"}`;
    renderPromptSuite();
  });

  diagBtnEl.addEventListener("click", () => {
    const open = diagPanelEl.style.display !== "flex";
    diagPanelEl.style.display = open ? "flex" : "none";
    if (open) renderDiagPanel();
  });
  document.getElementById("btn-close-diag").addEventListener("click", () => {
    diagPanelEl.style.display = "none";
  });
  document.getElementById("btn-copy-report").addEventListener("click", async (e) => {
    const report = buildTuningReportText();
    try {
      await navigator.clipboard.writeText(report);
      e.target.textContent = "✅ Copied! Paste in Chat";
      setTimeout(() => { e.target.textContent = "📋 Copy Report for Chat"; }, 1800);
    } catch (_) {}
  });
  document.getElementById("btn-reset-diag").addEventListener("click", () => {
    diag.promptsDone = 0; diag.wordsGraded = 0; diag.wordsMatched = 0;
    diag.saves = []; diag.hijacks = []; diag.missedTypos = []; diag.misSwipes = [];
    diag.undos = []; diag.spacebarMisses = 0; diag.totalWpmSum = 0; diag.wpmSamples = 0;
    updateDiagBadge(); renderDiagPanel();
  });

  document.getElementById("btn-prev-p").addEventListener("click", () => {
    promptIdx = (promptIdx - 1 + USER_PROMPTS.length) % USER_PROMPTS.length;
    clearComposerOnly();
    renderPromptSuite();
  });
  document.getElementById("btn-next-p").addEventListener("click", () => {
    promptIdx = (promptIdx + 1) % USER_PROMPTS.length;
    clearComposerOnly();
    renderPromptSuite();
  });

  document.getElementById("btn-swipe").addEventListener("click", (e) => {
    swipeOn = !swipeOn;
    e.currentTarget.classList.toggle("active", swipeOn);
    e.currentTarget.textContent = `Glide Swipe: ${swipeOn ? "ON" : "OFF"}`;
    if (localEngine) localEngine.swipeEnabled = swipeOn;
  });

  document.getElementById("btn-numrow").addEventListener("click", (e) => {
    showNumberRow = !showNumberRow;
    e.currentTarget.classList.toggle("active", showNumberRow);
    e.currentTarget.textContent = `Num Row: ${showNumberRow ? "ON" : "OFF"}`;
    if (localEngine) { localEngine.showNumberRow = showNumberRow; localEngine.rebuildLayout(); }
    refreshLayout();
  });

  document.getElementById("btn-autocorrect").addEventListener("click", (e) => {
    autocorrectOn = !autocorrectOn;
    e.currentTarget.classList.toggle("active", autocorrectOn);
    e.currentTarget.textContent = `Autocorrect: ${autocorrectOn ? "ON" : "OFF"}`;
    if (localEngine) localEngine.autocorrect = autocorrectOn;
  });

  document.getElementById("btn-theme").addEventListener("click", (e) => {
    themeIdx = (themeIdx + 1) % themes.length;
    const t = themes[themeIdx];
    document.body.setAttribute("data-theme", t);
    const names = { dark: "Dark", oled: "OLED", light: "Light", cyber: "Cyber" };
    e.currentTarget.textContent = `Theme: ${names[t]}`;
  });

  document.getElementById("btn-hand").addEventListener("click", () => {
    setOneHandedMode((oneHandedMode + 1) % 3);
  });

  document.getElementById("btn-heatmap").addEventListener("click", (e) => {
    showHitDots = !showHitDots;
    e.currentTarget.classList.toggle("active", showHitDots);
    e.currentTarget.textContent = `Hit Dots: ${showHitDots ? "ON" : "OFF"}`;
    if (!showHitDots) dotsLayerEl.innerHTML = "";
  });

  document.getElementById("btn-undo").addEventListener("click", () => {
    const t0 = performance.now();
    if (localEngine) applyPayload(localEngine.undoAction(), performance.now() - t0, "undo");
  });
  document.getElementById("btn-redo").addEventListener("click", () => {
    const t0 = performance.now();
    if (localEngine) applyPayload(localEngine.redoAction(), performance.now() - t0, "redo");
  });
  document.querySelectorAll("[data-wrap]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const [o, c] = JSON.parse(btn.dataset.wrap);
      const t0 = performance.now();
      if (localEngine) applyPayload(localEngine.wrapWithPair(o, c), performance.now() - t0, "wrap");
    });
  });

  document.getElementById("btn-copy").addEventListener("click", async (e) => {
    const full = textBefore + textAfter;
    if (full.trim() && localEngine) localEngine.pushClipboard(full);
    try {
      await navigator.clipboard.writeText(full);
      e.target.textContent = "Copied!";
      setTimeout(() => { e.target.textContent = "Copy"; }, 1200);
    } catch (_) {}
  });

  function clearComposerOnly() {
    textBefore = ""; textAfter = ""; firstTapTime = 0; totalCharsTyped = 0;
    promptCommitLog = [];
    dotsLayerEl.innerHTML = "";
    if (localEngine) {
      const savedCalOffsets = localEngine.calibOffsets;
      const savedCalCounts = localEngine.calibCounts;
      const savedBigrams = localEngine.personalBigrams;
      const savedClips = localEngine.clipboardRing;
      const savedRecents = localEngine.paletteRecents;
      localEngine = new window.LocalCrispEngine(showNumberRow);
      localEngine.autocorrect = autocorrectOn;
      localEngine.swipeEnabled = swipeOn;
      localEngine.setOneHanded(oneHandedMode);
      localEngine.calibOffsets = savedCalOffsets;
      localEngine.calibCounts = savedCalCounts;
      localEngine.personalBigrams = savedBigrams;
      localEngine.clipboardRing = savedClips;
      localEngine.paletteRecents = savedRecents;
    }
    refreshLayout();
    renderEditor();
    updateCandidateAndEmojiBars({ candidates: localEngine ? localEngine.candidates.map((c) => c.text) : [], auto_index: -1 });
  }
  document.getElementById("btn-clear").addEventListener("click", clearComposerOnly);

  document.getElementById("btn-bench").addEventListener("click", async () => {
    if (!layoutSnap) return;
    const wasSuite = suiteEnabled;
    suiteEnabled = false;
    renderPromptSuite();
    clearComposerOnly();
    benchBannerEl.style.display = "block";
    benchBannerEl.textContent = "Running live 20-word noisy DTW Swipe benchmark…";
    const words = [
      "iphone", "keyboard", "definitely", "working", "bluesky",
      "tomorrow", "awesome", "together", "ridiculous", "problem",
      "computer", "message", "morning", "because", "something",
      "different", "through", "question", "actually", "unfortunately"
    ];
    const keyCenter = (ch) => {
      const k = layoutSnap.keys.find((x) => x.kind === "char" && x.label.toLowerCase() === ch);
      return k ? [k.x + k.w * 0.5, k.y + k.h * 0.5] : null;
    };
    const rect = wrapEl.getBoundingClientRect();
    let totalSwipeMs = 0, hits = 0;

    for (const w of words) {
      const anchors = [];
      for (const ch of w) {
        const pt = keyCenter(ch);
        if (pt && (!anchors.length || anchors[anchors.length - 1][0] !== pt[0] || anchors[anchors.length - 1][1] !== pt[1])) anchors.push(pt);
      }
      const normPts = [], pxPts = [];
      for (let s = 0; s < anchors.length - 1; s++) {
        const a = anchors[s], b = anchors[s + 1];
        for (let k = 0; k < 6; k++) {
          const t = k / 6;
          const nx = a[0] + t * (b[0] - a[0]) + Math.sin(s * 7 + k * 3) * 0.015;
          const ny = a[1] + t * (b[1] - a[1]) + Math.cos(s * 5 + k * 11) * 0.012;
          normPts.push([nx, ny]); pxPts.push([nx * rect.width, ny * rect.height]);
        }
      }
      const last = anchors[anchors.length - 1];
      normPts.push([last[0], last[1]]); pxPts.push([last[0] * rect.width, last[1] * rect.height]);

      drawSwipeRibbon(pxPts, 0.95);
      const t0 = performance.now();
      commitSwipe(normPts, performance.now());
      totalSwipeMs += (performance.now() - t0);
      if (textBefore.toLowerCase().endsWith(w)) hits++;
      await new Promise((r) => setTimeout(r, 45));
    }
    fadeClearSwipeRibbon([]);
    const avgUs = Math.round((totalSwipeMs / words.length) * 1000);
    benchBannerEl.textContent = `✅ 20-Swipe Demo: ${hits}/20 (${hits * 5}%) Top-1 · ${avgUs} µs/swipe across ${(layoutSnap.word_count || 20900).toLocaleString()} words!`;
    suiteEnabled = wasSuite;
  });

  function boot() {
    syncViewportHeight();
    localEngine = new window.LocalCrispEngine(false); // Number row OFF by default!
    try {
      const savedLM = localStorage.getItem("crispkey_personal_lm_v3_1");
      if (savedLM) localEngine.importPersonalLM(savedLM);
    } catch (_) {}
    statusEl.textContent = `CrispKey v3 (${localEngine.wordCount().toLocaleString()}w)`;
    refreshLayout();
    renderEditor();
    updateCandidateAndEmojiBars({ candidates: localEngine.candidates.map((c) => c.text), auto_index: -1 });
  }

  boot();
})();
