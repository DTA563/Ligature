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

const EN_GB_WORDS = new Set([
  "colour", "colours", "coloured", "colourful", "behaviour", "behaviours",
  "behavioural", "favour", "favours", "favoured", "favourite", "favourites",
  "organise", "organised", "organising", "organisation", "centre", "centres",
  "centred", "metre", "metres", "litre", "litres", "theatre", "programme",
  "programmes", "defence", "offence", "licence", "practise", "grey", "cheque",
  "tyre", "honour", "labour", "neighbour", "flavour", "harbour", "travelling",
  "travelled", "cancelled", "cancelling", "realise", "recognise", "analyse",
  "apologise", "summarise", "optimise", "customise", "authorise",
]);

const SPLIT_WORDS: Record<string, string> = {
  alot: "a lot",
  atleast: "at least",
  incase: "in case",
  thankyou: "thank you",
  aswell: "as well",
  infact: "in fact",
  eachother: "each other",
  nevermind: "never mind",
  highschool: "high school",
  noone: "no one",
  inspite: "in spite",
  abit: "a bit",
  infront: "in front",
  alittle: "a little",
  ofcourse: "of course",
  eventhough: "even though",
  rightnow: "right now",
  sortof: "sort of",
  kindof: "kind of",
  outof: "out of",
  goodmorning: "good morning",
  goodnight: "good night",
  goodafternoon: "good afternoon",
  bestfriend: "best friend",
  everytime: "every time",
};

const COMP_PREV = new Set([
  "better", "more", "less", "rather", "other", "greater", "higher", "lower",
  "bigger", "smaller", "faster", "slower", "earlier", "later", "older",
  "younger", "worse", "further", "farther", "longer", "shorter", "stronger",
  "weaker", "easier", "harder", "closer", "cheaper", "richer", "smarter",
]);
const FORM_PREV = new Set([
  "away", "apart", "aside", "heard", "coming", "borrowed", "recovering",
  "suffering", "far", "escaped", "prevented", "protected", "returned",
]);
const MODAL_PREV = new Set(["should", "could", "would", "must", "might"]);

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

const DOUBLE_WORD_SET = new Set([
  "the", "a", "an", "and", "to", "of", "in", "is", "it", "for", "on", "with",
  "at", "by", "my", "you", "i", "be", "are", "was", "this", "from", "or", "as", "we",
]);

const TYPOGRAPHIC_SYMBOLS: Record<string, string> = {
  "--": "—",
  "->": "→",
  "<-": "←",
  "<->": "↔",
  "=>": "⇒",
};

interface MockState {
  enabled: boolean;
  autocorrectEnabled: boolean;
  currentApp: string | null;
  pauseReason: string | null;
  bufferedChars: number;
  ledgerEnabled: boolean;
  launchAtStartup: boolean;
  fixesApplied: number;
  charsSaved: number;
  recentApps: string[];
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
    fixesApplied: 0,
    charsSaved: 0,
    recentApps: ["notepad.exe", "winword.exe", "slack.exe"],
    nextLedgerId: 1,
    options: {
      strength: "standard",
      suggestOnlyGlobal: false,
      enableEnGb: true,
      enableEnNg: true,
      enablePcm: true,
      sentenceCapitalisation: true,
      capslockFix: true,
      doubleSpacePeriod: false,
      smartPunctuation: false,
      diacriticsHelper: true,
      wordSuggestions: true,
      doubleWordFix: true,
      typographicSymbols: true,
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
  const now = new Date();
  const iso = dateStamp();
  const year = String(now.getFullYear());
  const day = now.toLocaleDateString("en-US", { weekday: "long" });
  return snippet.body
    .replaceAll("{date}", iso)
    .replaceAll("{isodate}", iso)
    .replaceAll("{time}", nowLabel())
    .replaceAll("{day}", day)
    .replaceAll("{year}", year)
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
  const baseCount = 65_000;
  const packBonus =
    (state.options.enableEnGb ? 246 : 0) +
    (state.options.enableEnNg ? 186 : 0) +
    (state.options.enablePcm ? 91 : 0);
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
      fixesApplied: state.fixesApplied,
      charsSaved: state.charsSaved,
      recentApps: [...state.recentApps],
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

  upsertSnippetsBatch(snippets: SnippetDto[]): number {
    let count = 0;
    for (const snippet of snippets.slice(0, 500)) {
      const trigger = snippet.trigger.trim();
      const body = snippet.body.slice(0, 1024);
      if (!trigger || !body.trim()) continue;
      this.upsertSnippet({ trigger, body, allowVars: Boolean(snippet.allowVars) });
      count += 1;
    }
    return count;
  },

  removeSnippetsBatch(triggers: string[]): number {
    const drop = new Set(
      triggers
        .slice(0, 500)
        .map((t) => t.trim().toLowerCase())
        .filter(Boolean),
    );
    const before = state.snippets.length;
    state.snippets = state.snippets.filter(
      (s) => !drop.has(s.trigger.toLowerCase()),
    );
    return Math.max(0, before - state.snippets.length);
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
    state.fixesApplied = 0;
    state.charsSaved = 0;
    state.recentApps = [];
  },

  importSettingsJson(json: string): void {
    if (json.length > 256 * 1024) {
      throw new Error("settings file exceeds 256 KiB limit");
    }
    const parsed = JSON.parse(json) as Partial<SettingsExportDto>;
    if (!parsed || typeof parsed !== "object" || !parsed.options) {
      throw new Error("invalid settings JSON: missing options");
    }
    state.options = { ...state.options, ...parsed.options };
    state.autocorrectEnabled = !state.options.suggestOnlyGlobal;
    if (Array.isArray(parsed.appRules)) {
      for (const rule of parsed.appRules.slice(0, 500)) {
        if (rule?.exe && rule?.mode) this.setMode(rule.exe, rule.mode);
      }
    }
    if (Array.isArray(parsed.userWords)) {
      for (const entry of parsed.userWords.slice(0, 500)) {
        if (entry?.word) this.addWord(entry.word, entry.kind ?? "personal");
      }
    }
    if (Array.isArray(parsed.snippets)) {
      for (const snippet of parsed.snippets.slice(0, 500)) {
        if (snippet?.trigger && snippet?.body) this.upsertSnippet(snippet);
      }
    }
    if (Array.isArray(parsed.neverCorrect)) {
      for (const nc of parsed.neverCorrect.slice(0, 500)) {
        const w = nc?.word?.trim().toLowerCase();
        if (!w) continue;
        if (
          !state.neverCorrect.some(
            (existing) =>
              existing.word.toLowerCase() === w && existing.app === (nc.app ?? null),
          )
        ) {
          state.neverCorrect = [...state.neverCorrect, { word: w, app: nc.app ?? null }];
        }
      }
    }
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

    // Ellipsis (`...` -> `…`) under typographic symbols.
    if (
      state.options.typographicSymbols &&
      !state.options.suggestOnlyGlobal &&
      nextText.length === previousText.length + 1 &&
      nextText.endsWith("...")
    ) {
      state.bufferedChars = 0;
      const beforeDots = nextText.slice(0, -3);
      state.fixesApplied += 1;
      state.charsSaved += 2;
      return {
        text: `${beforeDots}…`,
        bufferedChars: 0,
        appliedFix: {
          original: "...",
          replacement: "…",
          appId,
          startOffset: beforeDots.length,
          endOffset: beforeDots.length + 1,
        },
        suggestion: null,
        undoNotice: null,
        undoneWord: null,
      };
    }

    // Opt-in smart punctuation spacing (`word ,` -> `word,`).
    if (
      state.options.smartPunctuation &&
      !state.options.suggestOnlyGlobal &&
      nextText.length === previousText.length + 1 &&
      /[\p{L}\p{N}] [,.?!]$/u.test(nextText)
    ) {
      state.bufferedChars = 0;
      const punct = nextText.slice(-1);
      const beforeSpace = nextText.slice(0, -2);
      state.fixesApplied += 1;
      state.charsSaved += 1;
      return {
        text: `${beforeSpace}${punct}`,
        bufferedChars: 0,
        appliedFix: {
          original: ` ${punct}`,
          replacement: punct,
          appId,
          startOffset: beforeSpace.length,
          endOffset: beforeSpace.length + 1,
        },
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
    // Strip trailing dot only if not using single-char non-'i' diacritic helper.
    let word = rawWord;
    let extraTrailing = "";
    if (
      word.endsWith(".") &&
      !(
        state.options.diacriticsHelper &&
        word.length === 2 &&
        word.charAt(0).toLowerCase() !== "i" &&
        applyDiacriticShortcut(word)
      )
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
      (state.options.enableEnGb && EN_GB_WORDS.has(lower)) ||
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

    const suggestMode =
      input.suggestOnlyOverride ?? state.options.suggestOnlyGlobal;

    let candidate: string | null = null;

    // 0. Typographic shortcuts (`--` -> `—`, `->` -> `→`, exact token only)
    if (
      state.options.typographicSymbols &&
      word in TYPOGRAPHIC_SYMBOLS &&
      /^\s+$/.test(boundary)
    ) {
      candidate = TYPOGRAPHIC_SYMBOLS[word];
    }

    // 0.5. Accidental double-word collapse (`the the ` -> `the `)
    if (
      !candidate &&
      !suggestMode &&
      state.options.doubleWordFix &&
      DOUBLE_WORD_SET.has(lower) &&
      prefix.endsWith(" ")
    ) {
      const prevMatch = prefix.trimEnd().match(/([^\s]+)$/);
      if (prevMatch && prevMatch[1].toLowerCase() === lower) {
        const basePrefix = prefix.slice(0, -1);
        const updatedText = `${basePrefix}${extraTrailing}${boundary}`;
        state.fixesApplied += 1;
        state.charsSaved += word.length;
        pushLedgerEntry(word, "", appId, "fixed");
        return {
          text: updatedText,
          bufferedChars: 0,
          appliedFix: {
            original: ` ${word}`,
            replacement: "",
            appId,
            startOffset: basePrefix.length,
            endOffset: basePrefix.length,
          },
          suggestion: null,
          undoNotice: null,
          undoneWord: null,
        };
      }
    }

    // 1. Snippets (case-preserving for lowercase triggers)
    const matchedSnippet = state.snippets.find(
      (s) => s.trigger === word || s.trigger.toLowerCase() === lower,
    );
    if (!candidate && matchedSnippet) {
      const expanded = expandSnippetBody(matchedSnippet);
      candidate =
        word !== lower && matchedSnippet.trigger === lower
          ? applyCasingLike(word, expanded)
          : expanded;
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

    // 4. Contractions, split words, contextual fixes & typos (skip URLs, emails, code identifiers, proper nouns)
    const prevWordMatch = prefix.endsWith(" ")
      ? prefix.trimEnd().match(/([^\s]+)$/)
      : null;
    const prevWordLower = prevWordMatch ? prevWordMatch[1].toLowerCase() : null;
    if (!candidate && !shouldSkipToken(word, atSentenceStart)) {
      if (lower in CONTRACTIONS) {
        candidate = applyCasingLike(word, CONTRACTIONS[lower]);
      } else if (lower in SPLIT_WORDS) {
        candidate = applyCasingLike(word, SPLIT_WORDS[lower]);
      } else if (prevWordLower && lower === "then" && COMP_PREV.has(prevWordLower)) {
        candidate = applyCasingLike(word, "than");
      } else if (prevWordLower && lower === "form" && FORM_PREV.has(prevWordLower)) {
        candidate = applyCasingLike(word, "from");
      } else if (prevWordLower && lower === "of" && MODAL_PREV.has(prevWordLower)) {
        candidate = applyCasingLike(word, "have");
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
    state.fixesApplied += 1;
    state.charsSaved += candidate.startsWith(word)
      ? Math.max(0, candidate.length - word.length)
      : word.length;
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
      kind?: "correction" | "completion" | "nextWord";
      appendSpace?: boolean;
      alternatives?: string[];
    },
  ): { text: string; ledgerUpdated: boolean } {
    const before = text.slice(0, suggestion.startOffset);
    const after = text.slice(suggestion.endOffset);
    const needsSpace =
      Boolean(suggestion.appendSpace) && !/^\s/.test(after);
    const nextText = `${before}${suggestion.candidate}${needsSpace ? " " : ""}${after}`;
    state.fixesApplied += 1;
    state.charsSaved += suggestion.candidate.startsWith(suggestion.original)
      ? Math.max(0, suggestion.candidate.length - suggestion.original.length)
      : suggestion.original.length;
    if (suggestion.original) {
      pushLedgerEntry(
        suggestion.original,
        suggestion.candidate,
        "ligature-sandbox",
        "fixed",
      );
    }
    return { text: nextText, ledgerUpdated: state.ledgerEnabled };
  },
};
