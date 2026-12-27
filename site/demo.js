(function () {
  "use strict";

  const TYPOS = {
    teh: "the",
    taht: "that",
    tryong: "trying",
    recieve: "receive",
    definately: "definitely",
    seperate: "separate",
    occured: "occurred",
    spelllings: "spellings",
    disapointing: "disappointing",
    publically: "publicly",
    dont: "don't",
    cant: "can't",
    wont: "won't",
    didnt: "didn't",
    doesnt: "doesn't",
    isnt: "isn't",
    im: "I'm",
    ive: "I've",
    thats: "that's",
    whats: "what's",
    theres: "there's",
    youre: "you're",
    theyre: "they're",
    i: "I",
    "i'm": "I'm",
    "i've": "I've",
    "i'll": "I'll",
    "i'd": "I'd",
    alot: "a lot",
    atleast: "at least",
    incase: "in case",
    thankyou: "thank you",
    aswell: "as well",
    infact: "in fact",
  };

  const COMP_PREV = new Set(["better", "more", "less", "rather", "other", "faster", "slower", "bigger", "smaller"]);
  const FORM_PREV = new Set(["away", "apart", "aside", "heard", "coming", "returned"]);
  const MODAL_PREV = new Set(["should", "could", "would", "must", "might"]);

  const SEMICOLON_FIXES = {
    "don;t": "don't",
    "it;s": "it's",
    "i;m": "I'm",
    "can;t": "can't",
    "let;s": "let's",
    "you;re": "you're",
  };

  const SYMBOLS = {
    "--": "—",
    "->": "→",
    "<-": "←",
    "<->": "↔",
    "=>": "⇒",
  };

  const DOUBLE_WORDS = new Set([
    "the", "a", "an", "and", "to", "of", "in", "is", "it", "for",
    "on", "with", "at", "by", "my", "you", "i", "be", "are", "was",
  ]);

  const LOCAL_KEEP = new Set([
    "abeg", "wahala", "oga", "jollof", "danfo", "wetin", "dey", "abi",
    "lagos", "abuja", "adebayo", "chinedu", "honestly", "currently",
  ]);

  function applyCase(typed, replacement) {
    if (replacement === "I" || replacement.startsWith("I'")) return replacement;
    if (typed.charAt(0) === typed.charAt(0).toUpperCase() && typed.charAt(0) !== typed.charAt(0).toLowerCase()) {
      return replacement.charAt(0).toUpperCase() + replacement.slice(1);
    }
    return replacement;
  }

  const input = document.getElementById("demo-input");
  const status = document.getElementById("demo-status");
  if (input && status) {
    let lastText = "";
    input.addEventListener("input", () => {
      const value = input.value;
      const grew = value.length > lastText.length;
      lastText = value;
      if (!grew) return;

      if (value.endsWith("...")) {
        const updated = value.slice(0, -3) + "…";
        input.value = updated;
        lastText = updated;
        status.textContent = "Preview fix: ... → …";
        return;
      }

      const match = value.match(/^([\s\S]*?)([^\s]+)([ .,!?;:\n])$/);
      if (!match) return;
      const [, prefix, rawWord, boundary] = match;
      const lower = rawWord.toLowerCase();

      if (boundary === " " || boundary === "\n") {
        if (rawWord in SYMBOLS) {
          const updated = prefix + SYMBOLS[rawWord] + boundary;
          input.value = updated;
          lastText = updated;
          status.textContent = "Preview fix: " + rawWord + " → " + SYMBOLS[rawWord];
          return;
        }
        if (lower === "/naira") {
          const updated = prefix + "₦" + boundary;
          input.value = updated;
          lastText = updated;
          status.textContent = "Snippet: /naira → ₦";
          return;
        }
        if (lower === "/date" || lower === "/day") {
          const now = new Date();
          const out =
            lower === "/date"
              ? now.getFullYear() + "-" + String(now.getMonth() + 1).padStart(2, "0") + "-" + String(now.getDate()).padStart(2, "0")
              : now.toLocaleDateString("en-US", { weekday: "long" });
          const updated = prefix + out + boundary;
          input.value = updated;
          lastText = updated;
          status.textContent = "Snippet: " + lower + " → " + out;
          return;
        }
      }

      if (LOCAL_KEEP.has(lower)) {
        status.textContent = "Preserved local / valid word: " + rawWord;
        return;
      }

      if (DOUBLE_WORDS.has(lower) && prefix.endsWith(" ")) {
        const prev = prefix.trimEnd().match(/([^\s]+)$/);
        if (prev && prev[1].toLowerCase() === lower) {
          const updated = prefix.slice(0, prefix.length - rawWord.length - 1) + boundary;
          input.value = updated;
          lastText = updated;
          status.textContent = "Collapsed accidental repeat: " + rawWord + " " + rawWord + " → " + rawWord;
          return;
        }
      }

      let replacement = null;
      const prevMatch = prefix.endsWith(" ") ? prefix.trimEnd().match(/([^\s]+)$/) : null;
      const prevLower = prevMatch ? prevMatch[1].toLowerCase() : null;
      if (lower in SEMICOLON_FIXES) {
        replacement = applyCase(rawWord, SEMICOLON_FIXES[lower]);
      } else if (prevLower && lower === "then" && COMP_PREV.has(prevLower)) {
        replacement = applyCase(rawWord, "than");
      } else if (prevLower && lower === "form" && FORM_PREV.has(prevLower)) {
        replacement = applyCase(rawWord, "from");
      } else if (prevLower && lower === "of" && MODAL_PREV.has(prevLower)) {
        replacement = applyCase(rawWord, "have");
      } else if (lower in TYPOS) {
        replacement = applyCase(rawWord, TYPOS[lower]);
      }

      const trimmedPrefix = prefix.trimEnd();
      const atSentenceStart =
        trimmedPrefix.length === 0 ||
        /[.!?]$/.test(trimmedPrefix) ||
        prefix.endsWith("\n");
      if (atSentenceStart) {
        const base = replacement || rawWord;
        if (/^[a-z]/.test(base)) {
          replacement = base.charAt(0).toUpperCase() + base.slice(1);
        }
      }

      if (replacement && replacement !== rawWord) {
        const updated = prefix + replacement + boundary;
        input.value = updated;
        lastText = updated;
        status.textContent = "Preview fix: " + rawWord + " → " + replacement;
      }
    });
  }

  // Auto-playing typing cinema (paused offscreen and under prefers-reduced-motion)
  const cinemaEl = document.getElementById("cinema-text");
  const cinemaNote = document.getElementById("cinema-note");
  const cinemaCard = document.getElementById("cinema-card");
  if (!cinemaEl || !cinemaNote || !cinemaCard) return;

  const SCENES = [
    {
      typed: "i am tryong honestly",
      fixed: "I am trying honestly",
      note: "Fixes real typos, capitalises singular 'i', and preserves 'honestly'.",
    },
    {
      typed: "don;t worry -- abeg no wahala",
      fixed: "Don't worry — abeg no wahala",
      note: "Repairs semicolon typos, converts '--' to em-dash, and keeps Nigerian Pidgin untouched.",
    },
    {
      typed: "the the spelllings are disapointing -> fixed",
      fixed: "The spellings are disappointing → fixed",
      note: "Collapses accidental double words, fixes bounces/doubles, and renders arrows cleanly.",
    },
  ];

  const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduced) {
    cinemaEl.textContent = SCENES[0].fixed;
    cinemaNote.textContent = SCENES[0].note;
    return;
  }

  let sceneIdx = 0;
  let charIdx = 0;
  let phase = "typing";
  let timer = null;
  let inView = true;

  function schedule(ms) {
    if (timer) window.clearTimeout(timer);
    if (!inView || document.hidden) return;
    timer = window.setTimeout(step, ms);
  }

  function step() {
    const scene = SCENES[sceneIdx];
    if (phase === "typing") {
      charIdx += 1;
      cinemaEl.textContent = scene.typed.slice(0, charIdx);
      cinemaNote.textContent = "Typing locally in memory (<= 32-char buffer)...";
      if (charIdx >= scene.typed.length) {
        phase = "fixed";
        schedule(550);
      } else {
        schedule(48);
      }
    } else if (phase === "fixed") {
      cinemaEl.innerHTML = "";
      const span = document.createElement("span");
      span.className = "cinema-fix";
      span.textContent = scene.fixed;
      cinemaEl.appendChild(span);
      cinemaNote.textContent = scene.note;
      phase = "next";
      schedule(2400);
    } else {
      sceneIdx = (sceneIdx + 1) % SCENES.length;
      charIdx = 0;
      phase = "typing";
      cinemaEl.textContent = "";
      schedule(350);
    }
  }

  if ("IntersectionObserver" in window) {
    const observer = new IntersectionObserver(
      (entries) => {
        inView = entries.some((e) => e.isIntersecting);
        if (inView && !document.hidden) {
          schedule(120);
        } else if (timer) {
          window.clearTimeout(timer);
          timer = null;
        }
      },
      { threshold: 0.1 },
    );
    observer.observe(cinemaCard);
  }

  document.addEventListener("visibilitychange", () => {
    if (document.hidden && timer) {
      window.clearTimeout(timer);
      timer = null;
    } else if (!document.hidden && inView) {
      schedule(120);
    }
  });

  schedule(300);
})();
