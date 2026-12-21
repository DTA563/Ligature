import type {
  AppMode,
  AppRuleDto,
  EngineOptionsDto,
  LedgerEntryDto,
  NeverCorrectDto,
  SettingsExportDto,
  SnippetDto,
  StartupStateDto,
  StatusDto,
  Strength,
  TestFieldInput,
  TestFieldResult,
  UserWordDto,
  WordKind,
} from "./types";

const BASE_TYPOS: Record<string, string> = {
  teh: "the",
  recieve: "receive",
  seperate: "separate",
  definately: "definitely",
  occured: "occurred",
  untill: "until",
  wierd: "weird",
  thier: "their",
  acheive: "achieve",
  goverment: "government",
  calender: "calendar",
};

const CONTRACTIONS: Record<string, string> = {
  i: "I",
  im: "I'm",
  ive: "I've",
  dont: "don't",
  cant: "can't",
  wont: "won't",
  didnt: "didn't",
  doesnt: "doesn't",
  isnt: "isn't",
  arent: "aren't",
  wasnt: "wasn't",
  werent: "weren't",
  havent: "haven't",
  hasnt: "hasn't",
  wouldnt: "wouldn't",
  couldnt: "couldn't",
  shouldnt: "shouldn't",
  youre: "you're",
  theyre: "they're",
  weve: "we've",
};

const EAGER_EXTRA_TYPOS: Record<string, string> = {
  adn: "and",
  waht: "what",
  taht: "that",
  jsut: "just",
  becuase: "because",
};

const EN_NG_WORDS = new Set([
  "abeg",
  "wahala",
  "oga",
  "naija",
  "jollof",
  "danfo",
  "okada",
  "keke",
  "suya",
  "garri",
  "ankara",
  "agbada",
  "lagos",
  "abuja",
]);

const PCM_WORDS = new Set([
  "abeg",
  "dey",
  "wetin",
  "abi",
  "shey",
  "wahala",
  "una",
  "pikin",
  "chop",
  "sabi",
  "yarn",
  "gist",
  "palava",
  "katakata",
  "waka",
]);

const DIACRITIC_MAP: Record<string, string> = {
  o: "ọ",
  O: "Ọ",
  e: "ẹ",
  E: "Ẹ",
  s: "ṣ",
  S: "Ṣ",
  i: "ị",
  I: "Ị",
  u: "ụ",
  U: "Ụ",
  n: "ṅ",
  N: "Ṅ",
};

const MAX_BUFFER_CHARS = 32;
const MAX_LEDGER_ENTRIES = 50;

interface MockState {
  enabled: boolean;
  autocorrectEnabled: boolean;
  currentApp: string | null;
  pauseReason: string | null;
  bufferedChars: number;
  ledgerEnabled: boolean;
  launchAtStartup: boolean;
  nextLedgerId: number;
  options: EngineOptionsDto;
  appRules: AppRuleDto[];
  userWords: UserWordDto[];
  snippets: SnippetDto[];
  neverCorrect: NeverCorrectDto[];
  ledger: LedgerEntryDto[];
}

function createInitialState(): MockState {
  return {
    enabled: true,
    autocorrectEnabled: true,
    currentApp: "notepad.exe",
    pauseReason: null,
    bufferedChars: 0,
    ledgerEnabled: false,
    launchAtStartup: true,
    nextLedgerId: 1,
    options: {
      strength: "standard",
      suggestOnlyGlobal: false,
      enableEnNg: true,
      enablePcm: true,
      sentenceCapitalisation: true,
      capslockFix: true,
      doubleSpacePeriod: false,
      diacriticsHelper: true,
      theme: "system",
      dyslexiaFont: false,
      hotkey: "Ctrl+Alt+P",
    },
    appRules: [
      { exe: "notepad.exe", mode: "autocorrect" },
      { exe: "winword.exe", mode: "autocorrect" },
      { exe: "slack.exe", mode: "suggestOnly" },
      { exe: "windowsterminal.exe", mode: "off" },
      { exe: "code.exe", mode: "off" },
      { exe: "1password.exe", mode: "off" },
    ],
    userWords: [
      { word: "Ligature", kind: "personal" },
      { word: "Tauri", kind: "personal" },
      { word: "abeg", kind: "localPack" },
      { word: "wahala", kind: "localPack" },
    ],
    snippets: [
      { trigger: "omw", body: "On my way!", allowVars: false },
      { trigger: "brb", body: "Be right back.", allowVars: false },
      { trigger: "sig", body: "Sent on {date} at {time}", allowVars: true },
    ],
    neverCorrect: [],
    ledger: [],
  };
}

let state: MockState = createInitialState();

function nowLabel(): string {
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

function dateStamp(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

function applyCasingLike(typed: string, replacement: string): string {
  if (replacement === "I" || replacement.startsWith("I'")) {
    return replacement;
  }
  const letters = [...typed].filter((ch) => /\p{L}/u.test(ch));
  if (letters.length >= 2 && letters.every((ch) => ch === ch.toUpperCase())) {
    return replacement.toUpperCase();
  }
  const first = [...typed][0];
  if (first && first === first.toUpperCase() && first !== first.toLowerCase()) {
    return replacement.charAt(0).toUpperCase() + replacement.slice(1);
  }
  return replacement;
}

function fixCapsLockAccident(word: string): string | null {
  const chars = [...word];
  if (chars.length < 3) return null;
  const [first, ...rest] = chars;
  if (
    !/\p{L}/u.test(first) ||
    first !== first.toLowerCase() ||
    first === first.toUpperCase()
  ) {
    return null;
  }
  if (
    !rest.every(
      (ch) => /\p{L}/u.test(ch) && ch === ch.toUpperCase() && ch !== ch.toLowerCase(),
    )
  ) {
    return null;
  }
  return first.toUpperCase() + rest.map((ch) => ch.toLowerCase()).join("");
}

function applyDiacriticShortcut(word: string): string | null {
  if (word.length < 2 || !word.endsWith(".")) return null;
  const prefix = word.slice(0, -1);
  const chars = [...prefix];
  const last = chars[chars.length - 1];
  if (!last || !(last in DIACRITIC_MAP)) return null;
  chars[chars.length - 1] = DIACRITIC_MAP[last];
  return chars.join("");
}

function expandSnippetBody(snippet: SnippetDto): string {
  if (!snippet.allowVars) return snippet.body;
  return snippet.body
    .replaceAll("{date}", dateStamp())
    .replaceAll("{time}", nowLabel())
    .replaceAll("{clipboard}", "clipboard-text");
}

function shouldSkipToken(word: string, atSentenceStart: boolean): boolean {
  const lower = word.toLowerCase();
  if (
    lower.startsWith("http://") ||
    lower.startsWith("https://") ||
    lower.startsWith("www.")
  ) {
    return true;
  }
  if (
    word.includes("@") ||
    word.includes("/") ||
    word.includes("\\") ||
    word.includes("_") ||
    word.startsWith("$") ||
    word.startsWith("#") ||
    /\d/.test(word)
  ) {
    return true;
  }
  const chars = [...word];
  if (chars.length === 0) return true;
  const [first, ...rest] = chars;
  if (
    first === first.toLowerCase() &&
    first !== first.toUpperCase() &&
    rest.some((c) => c === c.toUpperCase() && c !== c.toLowerCase())
  ) {
    return true;
  }
  if (
    !atSentenceStart &&
    first === first.toUpperCase() &&
    first !== first.toLowerCase() &&
    rest.length > 0 &&
    rest.every((c) => c === c.toLowerCase())
  ) {
    return true;
  }
  return false;
}

function pushLedgerEntry(
  original: string,
  replacement: string,
  appId: string,
  kind: "fixed" | "kept",
): void {
  if (!state.ledgerEnabled) return;
  const entry: LedgerEntryDto = {
    id: state.nextLedgerId++,
    original,
    replacement,
    appId,
    kind,
    timestampLabel: nowLabel(),
  };
  state.ledger = [entry, ...state.ledger].slice(0, MAX_LEDGER_ENTRIES);
}

function computeActiveMode(): AppMode {
  if (!state.enabled) return "off";
  if (state.options.suggestOnlyGlobal || !state.autocorrectEnabled) {
    return "suggestOnly";
  }
  const activeApp = state.currentApp;
  if (!activeApp) return "suggestOnly";
  const rule = state.appRules.find(
    (item) => item.exe.toLowerCase() === activeApp.toLowerCase(),
  );
  return rule ? rule.mode : "suggestOnly";
}

function computeDictionaryCount(): number {
  const baseCount = 48_200;
  const packBonus =
    (state.options.enableEnNg ? 420 : 0) + (state.options.enablePcm ? 310 : 0);
  return baseCount + packBonus + state.userWords.length;
}

export const mockBackend = {
  reset(): void {
    state = createInitialState();
  },

  setSimulatedContext(patch: {
    currentApp?: string | null;
    pauseReason?: string | null;
  }): StatusDto {
    if (patch.currentApp !== undefined) {
      if (patch.currentApp === null) {
        state.currentApp = null;
      } else {
        const trimmed = patch.currentApp.trim();
        state.currentApp = trimmed.length > 0 ? trimmed : null;
      }
    }
    if (patch.pauseReason !== undefined) {
      state.pauseReason = patch.pauseReason;
    }
    return this.getStatus();
  },

  getStatus(): StatusDto {
    const mode = state.pauseReason ? "off" : computeActiveMode();
    return {
      enabled: state.enabled,
      autocorrectEnabled: state.autocorrectEnabled,
      mode,
      currentApp: state.currentApp,
      pauseReason: state.pauseReason,
      bufferedChars: state.bufferedChars,
      networkActivity: false,
      ledgerEnabled: state.ledgerEnabled,
      dictionaryWords: computeDictionaryCount(),
    };
  },

  setEnabled(enabled: boolean): StatusDto {
    state.enabled = enabled;
    if (!enabled) {
      state.bufferedChars = 0;
    }
    return this.getStatus();
  },

  setMode(exe: string, mode: AppMode): AppRuleDto[] {
    const normalized = exe.trim().toLowerCase();
    if (!normalized) return this.listApps();
    const existing = state.appRules.find((r) => r.exe === normalized);
    if (existing) {
      existing.mode = mode;
    } else {
      state.appRules = [...state.appRules, { exe: normalized, mode }];
    }
    return this.listApps();
  },

  removeAppRule(exe: string): AppRuleDto[] {
    const normalized = exe.trim().toLowerCase();
    state.appRules = state.appRules.filter((r) => r.exe !== normalized);
    return this.listApps();
  },

  listApps(): AppRuleDto[] {
    return state.appRules.map((item) => ({ ...item }));
  },

  addWord(word: string, kind: WordKind = "personal"): UserWordDto[] {
    const trimmed = word.trim();
    if (!trimmed) return this.listWords();
    const exists = state.userWords.some(
      (w) => w.word.toLowerCase() === trimmed.toLowerCase(),
    );
    if (!exists) {
      state.userWords = [...state.userWords, { word: trimmed, kind }];
    }
    return this.listWords();
  },

  removeWord(word: string): UserWordDto[] {
    const normalized = word.trim().toLowerCase();
    state.userWords = state.userWords.filter(
      (w) => w.word.toLowerCase() !== normalized,
    );
    return this.listWords();
  },

  listWords(): UserWordDto[] {
    return state.userWords.map((w) => ({ ...w }));
  },

  upsertSnippet(snippet: SnippetDto): SnippetDto[] {
    const trigger = snippet.trigger.trim();
    const body = snippet.body.slice(0, 1024);
    if (!trigger || !body.trim()) return this.listSnippets();
    const index = state.snippets.findIndex(
      (s) => s.trigger.toLowerCase() === trigger.toLowerCase(),
    );
    const nextItem: SnippetDto = {
      trigger,
      body,
      allowVars: Boolean(snippet.allowVars),
    };
    if (index >= 0) {
      state.snippets = state.snippets.map((item, idx) =>
        idx === index ? nextItem : item,
      );
    } else {
      state.snippets = [...state.snippets, nextItem];
    }
    return this.listSnippets();
  },

  removeSnippet(trigger: string): SnippetDto[] {
    const normalized = trigger.trim().toLowerCase();
    state.snippets = state.snippets.filter(
      (s) => s.trigger.toLowerCase() !== normalized,
    );
    return this.listSnippets();
  },

  listSnippets(): SnippetDto[] {
    return state.snippets.map((s) => ({ ...s }));
  },

  getOptions(): EngineOptionsDto {
    return { ...state.options };
  },

  setStrength(strength: Strength): EngineOptionsDto {
    state.options = { ...state.options, strength };
    return this.getOptions();
  },

  setEngineOptions(options: EngineOptionsDto): EngineOptionsDto {
    state.options = { ...options };
    state.autocorrectEnabled = !options.suggestOnlyGlobal;
    return this.getOptions();
  },

  getLedger(): LedgerEntryDto[] {
    if (!state.ledgerEnabled) return [];
    return state.ledger.map((entry) => ({ ...entry }));
  },

  setLedgerEnabled(enabled: boolean): LedgerEntryDto[] {
    state.ledgerEnabled = enabled;
    if (!enabled) {
      state.ledger = [];
    }
    return this.getLedger();
  },

  undoLedgerEntry(id: number): LedgerEntryDto[] {
    const target = state.ledger.find((entry) => entry.id === id);
    if (target && target.kind === "fixed") {
      const exists = state.neverCorrect.some(
        (rule) =>
          rule.word.toLowerCase() === target.original.toLowerCase() &&
          (rule.app === null || rule.app === target.appId),
      );
      if (!exists) {
        state.neverCorrect = [
          ...state.neverCorrect,
          { word: target.original, app: target.appId },
        ];
      }
    }
    state.ledger = state.ledger.filter((entry) => entry.id !== id);
    return this.getLedger();
  },

  wipeEverything(): void {
    state.userWords = [];
    state.snippets = [];
    state.neverCorrect = [];
    state.appRules = [];
    state.ledger = [];
    state.ledgerEnabled = false;
    state.bufferedChars = 0;
  },

  getLaunchAtStartup(): StartupStateDto {
    return {
      enabled: state.launchAtStartup,
      supported: true,
      disabledByUserOrPolicy: false,
      kind: "msixTask",
    };
  },

  setLaunchAtStartup(enabled: boolean): StartupStateDto {
    state.launchAtStartup = enabled;
    return this.getLaunchAtStartup();
  },

  exportSettingsJson(): SettingsExportDto {
    return {
      options: this.getOptions(),
      appRules: this.listApps(),
      userWords: this.listWords(),
      snippets: this.listSnippets(),
      neverCorrect: state.neverCorrect.map((entry) => ({ ...entry })),
    };
  },

  evalTestField(input: TestFieldInput): TestFieldResult {
    const { previousText, nextText, keyPressed, lastAppliedFix } = input;
    const appId = "ligature-sandbox";

    // Handle immediate Backspace undo right after a fix was applied.
    if (
      lastAppliedFix &&
      (keyPressed === "Backspace" ||
        (nextText.length === previousText.length - 1 &&
          previousText.startsWith(nextText)))
    ) {
      const before = previousText.slice(0, lastAppliedFix.startOffset);
      const after = previousText.slice(lastAppliedFix.endOffset);
      const restored = `${before}${lastAppliedFix.original}${after}`;
      const lower = lastAppliedFix.original.toLowerCase();
      if (
        !state.neverCorrect.some(
          (item) =>
            item.word.toLowerCase() === lower &&
            (item.app === null || item.app === appId),
        )
      ) {
        state.neverCorrect = [
          ...state.neverCorrect,
          { word: lastAppliedFix.original, app: appId },
        ];
      }
      pushLedgerEntry(
        lastAppliedFix.original,
        lastAppliedFix.replacement,
        appId,
        "kept",
      );
      state.bufferedChars = 0;
      return {
        text: restored,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: `Got it — I'll leave '${lastAppliedFix.original}' alone`,
        undoneWord: lastAppliedFix.original,
      };
    }

    if (!state.enabled) {
      state.bufferedChars = 0;
      return {
        text: nextText,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    // Track current active word length honestly up to 32 chars.
    const trailingWordMatch = nextText.match(/([^\s.,!?;:()[\]{}"']+)$/);
    if (trailingWordMatch) {
      state.bufferedChars = Math.min(
        MAX_BUFFER_CHARS,
        [...trailingWordMatch[1]].length,
      );
      return {
        text: nextText,
        bufferedChars: state.bufferedChars,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    // Check double-space period before resetting buffer.
    if (
      state.options.doubleSpacePeriod &&
      nextText.length === previousText.length + 1 &&
      nextText.endsWith("  ") &&
      previousText.endsWith(" ") &&
      /\p{L} $/u.test(previousText)
    ) {
      state.bufferedChars = 0;
      const converted = `${nextText.slice(0, -2)}. `;
      return {
        text: converted,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    // Word boundary reached -> buffer clears to 0 immediately.
    state.bufferedChars = 0;

    // Match word right before a newly entered boundary character.
    const boundaryMatch = nextText.match(
      /([\s\S]*?)([^\s]+)([\s,!?;:]+)$/,
    );
    if (!boundaryMatch) {
      return {
        text: nextText,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    const [, prefix, rawWord, boundary] = boundaryMatch;
    // Strip trailing dot only if not using diacritic helper.
    let word = rawWord;
    let extraTrailing = "";
    if (
      word.endsWith(".") &&
      !(state.options.diacriticsHelper && applyDiacriticShortcut(word))
    ) {
      word = word.slice(0, -1);
      extraTrailing = ".";
    }

    if (!word) {
      return {
        text: nextText,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    const lower = word.toLowerCase();
    const isPersonal = state.userWords.some(
      (entry) => entry.word.toLowerCase() === lower,
    );
    const isNeverCorrect = state.neverCorrect.some(
      (entry) =>
        entry.word.toLowerCase() === lower &&
        (entry.app === null || entry.app === appId),
    );
    const isLocalPack =
      (state.options.enableEnNg && EN_NG_WORDS.has(lower)) ||
      (state.options.enablePcm && PCM_WORDS.has(lower));

    if (isPersonal || isNeverCorrect || isLocalPack) {
      return {
        text: nextText,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    const trimmedPrefix = prefix.trimEnd();
    const atSentenceStart =
      trimmedPrefix.length === 0 || /[.!?]$/.test(trimmedPrefix);

    let candidate: string | null = null;

    // 1. Snippets
    const matchedSnippet = state.snippets.find(
      (s) => s.trigger.toLowerCase() === lower,
    );
    if (matchedSnippet) {
      candidate = expandSnippetBody(matchedSnippet);
    }

    // 2. Yoruba / Igbo diacritics helper
    if (!candidate && state.options.diacriticsHelper) {
      const diacritic = applyDiacriticShortcut(word);
      if (diacritic) {
        candidate = diacritic;
      }
    }

    // 3. CapsLock-accident fix
    if (!candidate && state.options.capslockFix) {
      const capsFixed = fixCapsLockAccident(word);
      if (capsFixed) {
        candidate = capsFixed;
      }
    }

    // 4. Contractions & typos (skip URLs, emails, code identifiers, proper nouns)
    if (!candidate && !shouldSkipToken(word, atSentenceStart)) {
      if (lower in CONTRACTIONS) {
        candidate = applyCasingLike(word, CONTRACTIONS[lower]);
      } else if (lower in BASE_TYPOS) {
        candidate = applyCasingLike(word, BASE_TYPOS[lower]);
      } else if (
        state.options.strength === "eager" &&
        lower in EAGER_EXTRA_TYPOS
      ) {
        candidate = applyCasingLike(word, EAGER_EXTRA_TYPOS[lower]);
      }
    }

    // 5. Sentence capitalisation
    if (
      !candidate &&
      state.options.sentenceCapitalisation &&
      atSentenceStart &&
      word.length > 0 &&
      /^[a-z]/.test(word)
    ) {
      candidate = word.charAt(0).toUpperCase() + word.slice(1);
    }

    if (!candidate || candidate === word) {
      return {
        text: nextText,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    const suggestMode =
      input.suggestOnlyOverride ?? state.options.suggestOnlyGlobal;

    const startOffset = prefix.length;
    if (suggestMode) {
      return {
        text: nextText,
        bufferedChars: 0,
        appliedFix: null,
        suggestion: {
          original: word,
          candidate,
          startOffset,
          endOffset: startOffset + word.length,
        },
        undoNotice: null,
        undoneWord: null,
      };
    }

    const updatedText = `${prefix}${candidate}${extraTrailing}${boundary}`;
    pushLedgerEntry(word, candidate, appId, "fixed");

    return {
      text: updatedText,
      bufferedChars: 0,
      appliedFix: {
        original: word,
        replacement: candidate,
        appId,
        startOffset,
        endOffset: startOffset + candidate.length,
      },
      suggestion: null,
      undoNotice: null,
      undoneWord: null,
    };
  },

  acceptTestFieldSuggestion(
    text: string,
    suggestion: {
      original: string;
      candidate: string;
      startOffset: number;
      endOffset: number;
    },
  ): { text: string; ledgerUpdated: boolean } {
    const before = text.slice(0, suggestion.startOffset);
    const after = text.slice(suggestion.endOffset);
    const nextText = `${before}${suggestion.candidate}${after}`;
    pushLedgerEntry(
      suggestion.original,
      suggestion.candidate,
      "ligature-sandbox",
      "fixed",
    );
    return { text: nextText, ledgerUpdated: state.ledgerEnabled };
  },
};
