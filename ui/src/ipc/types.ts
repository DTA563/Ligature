export type AppMode = "off" | "suggestOnly" | "autocorrect";

export type Strength = "gentle" | "standard" | "eager";

export type ThemeMode = "system" | "light" | "dark";

export type WordKind = "personal" | "localPack";

export type LedgerKind = "fixed" | "kept";

export type StartupKind = "msixTask" | "registryRun" | "unsupported";

export interface StartupStateDto {
  enabled: boolean;
  supported: boolean;
  disabledByUserOrPolicy: boolean;
  kind: StartupKind;
}

export interface StatusDto {
  enabled: boolean;
  autocorrectEnabled: boolean;
  mode: AppMode;
  currentApp: string | null;
  pauseReason: string | null;
  bufferedChars: number;
  networkActivity: boolean;
  ledgerEnabled: boolean;
  dictionaryWords: number;
  fixesApplied: number;
  charsSaved: number;
  recentApps: string[];
}

export interface AppRuleDto {
  exe: string;
  mode: AppMode;
}

export interface UserWordDto {
  word: string;
  kind: WordKind;
}

export interface SnippetDto {
  trigger: string;
  body: string;
  allowVars: boolean;
}

export interface NeverCorrectDto {
  word: string;
  app: string | null;
}

export interface EngineOptionsDto {
  strength: Strength;
  suggestOnlyGlobal: boolean;
  enableEnGb: boolean;
  enableEnNg: boolean;
  enablePcm: boolean;
  sentenceCapitalisation: boolean;
  capslockFix: boolean;
  doubleSpacePeriod: boolean;
  smartPunctuation: boolean;
  diacriticsHelper: boolean;
  wordSuggestions: boolean;
  doubleWordFix: boolean;
  typographicSymbols: boolean;
  theme: ThemeMode;
  dyslexiaFont: boolean;
  hotkey: string;
}

export interface LedgerEntryDto {
  id: number;
  original: string;
  replacement: string;
  appId: string;
  kind: LedgerKind;
  timestampLabel: string;
}

export interface SettingsExportDto {
  options: EngineOptionsDto;
  appRules: AppRuleDto[];
  userWords: UserWordDto[];
  snippets: SnippetDto[];
  neverCorrect: NeverCorrectDto[];
}

export interface TestFieldInput {
  previousText: string;
  nextText: string;
  keyPressed?: string;
  suggestOnlyOverride?: boolean;
  lastAppliedFix?: {
    original: string;
    replacement: string;
    appId: string;
    startOffset: number;
    endOffset: number;
  } | null;
}

export interface TestFieldResult {
  text: string;
  bufferedChars: number;
  appliedFix: {
    original: string;
    replacement: string;
    appId: string;
    startOffset: number;
    endOffset: number;
  } | null;
  suggestion: {
    original: string;
    candidate: string;
    startOffset: number;
    endOffset: number;
    kind?: "correction" | "completion" | "nextWord";
    appendSpace?: boolean;
    alternatives?: string[];
  } | null;
  undoNotice: string | null;
  undoneWord: string | null;
}
