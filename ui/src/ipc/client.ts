import { mockBackend } from "./mockBackend";
import type {
  AppMode,
  AppRuleDto,
  EngineOptionsDto,
  LedgerEntryDto,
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

interface TauriInternals {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

function shouldUseMock(): boolean {
  if (import.meta.env?.VITE_MOCK_IPC === "1") {
    return true;
  }
  return (
    typeof window === "undefined" ||
    typeof window.__TAURI_INTERNALS__?.invoke !== "function"
  );
}

async function invokeIpc<T>(
  cmd: string,
  args: Record<string, unknown> | undefined,
  mockFn: () => T,
): Promise<T> {
  if (shouldUseMock()) {
    return mockFn();
  }
  return window.__TAURI_INTERNALS__!.invoke<T>(cmd, args);
}

export const ipcClient = {
  isMockMode(): boolean {
    return shouldUseMock();
  },

  getStatus(): Promise<StatusDto> {
    return invokeIpc("get_status", undefined, () => mockBackend.getStatus());
  },

  setEnabled(enabled: boolean): Promise<StatusDto> {
    return invokeIpc("set_enabled", { enabled }, () =>
      mockBackend.setEnabled(enabled),
    );
  },

  setMode(exe: string, mode: AppMode): Promise<AppRuleDto[]> {
    return invokeIpc("set_mode", { exe, mode }, () =>
      mockBackend.setMode(exe, mode),
    );
  },

  removeAppRule(exe: string): Promise<AppRuleDto[]> {
    return invokeIpc("remove_app_rule", { exe }, () =>
      mockBackend.removeAppRule(exe),
    );
  },

  listApps(): Promise<AppRuleDto[]> {
    return invokeIpc("list_apps", undefined, () => mockBackend.listApps());
  },

  addWord(word: string, kind: WordKind = "personal"): Promise<UserWordDto[]> {
    return invokeIpc("add_word", { word, kind }, () =>
      mockBackend.addWord(word, kind),
    );
  },

  removeWord(word: string): Promise<UserWordDto[]> {
    return invokeIpc("remove_word", { word }, () =>
      mockBackend.removeWord(word),
    );
  },

  listWords(): Promise<UserWordDto[]> {
    return invokeIpc("list_words", undefined, () => mockBackend.listWords());
  },

  upsertSnippet(snippet: SnippetDto): Promise<SnippetDto[]> {
    return invokeIpc("upsert_snippet", { snippet }, () =>
      mockBackend.upsertSnippet(snippet),
    );
  },

  removeSnippet(trigger: string): Promise<SnippetDto[]> {
    return invokeIpc("remove_snippet", { trigger }, () =>
      mockBackend.removeSnippet(trigger),
    );
  },

  upsertSnippetsBatch(snippets: SnippetDto[]): Promise<number> {
    return invokeIpc("upsert_snippets_batch", { snippets }, () =>
      mockBackend.upsertSnippetsBatch(snippets),
    );
  },

  removeSnippetsBatch(triggers: string[]): Promise<number> {
    return invokeIpc("remove_snippets_batch", { triggers }, () =>
      mockBackend.removeSnippetsBatch(triggers),
    );
  },

  listSnippets(): Promise<SnippetDto[]> {
    return invokeIpc("list_snippets", undefined, () =>
      mockBackend.listSnippets(),
    );
  },

  getOptions(): Promise<EngineOptionsDto> {
    return invokeIpc("get_options", undefined, () => mockBackend.getOptions());
  },

  setStrength(strength: Strength): Promise<EngineOptionsDto> {
    return invokeIpc("set_strength", { strength }, () =>
      mockBackend.setStrength(strength),
    );
  },

  setEngineOptions(options: EngineOptionsDto): Promise<EngineOptionsDto> {
    return invokeIpc("set_engine_options", { options }, () =>
      mockBackend.setEngineOptions(options),
    );
  },

  getLedger(): Promise<LedgerEntryDto[]> {
    return invokeIpc("get_ledger", undefined, () => mockBackend.getLedger());
  },

  setLedgerEnabled(enabled: boolean): Promise<LedgerEntryDto[]> {
    return invokeIpc("set_ledger_enabled", { enabled }, () =>
      mockBackend.setLedgerEnabled(enabled),
    );
  },

  undoLedgerEntry(id: number): Promise<LedgerEntryDto[]> {
    return invokeIpc("undo_ledger_entry", { id }, () =>
      mockBackend.undoLedgerEntry(id),
    );
  },

  wipeEverything(): Promise<void> {
    return invokeIpc("wipe_everything", undefined, () =>
      mockBackend.wipeEverything(),
    );
  },

  async exportSettingsJson(): Promise<SettingsExportDto> {
    if (shouldUseMock()) {
      return mockBackend.exportSettingsJson();
    }
    const raw = await window.__TAURI_INTERNALS__!.invoke<
      SettingsExportDto | string
    >("export_settings_json");
    if (typeof raw === "string") {
      return JSON.parse(raw) as SettingsExportDto;
    }
    return raw;
  },

  importSettingsJson(json: string): Promise<void> {
    return invokeIpc("import_settings_json", { json }, () => {
      mockBackend.importSettingsJson(json);
    });
  },

  getOnboardingCompleted(): Promise<boolean> {
    return invokeIpc("get_onboarding_completed", undefined, () => {
      try {
        return window.localStorage.getItem("ligature.onboardingDone") === "1";
      } catch {
        return false;
      }
    });
  },

  setOnboardingCompleted(completed: boolean): Promise<void> {
    return invokeIpc("complete_onboarding", { completed }, () => {
      try {
        if (completed) {
          window.localStorage.setItem("ligature.onboardingDone", "1");
        } else {
          window.localStorage.removeItem("ligature.onboardingDone");
        }
      } catch {
        // Ignore storage unavailability in restricted contexts.
      }
    });
  },

  getLaunchAtStartup(): Promise<StartupStateDto> {
    return invokeIpc("get_launch_at_startup", undefined, () =>
      mockBackend.getLaunchAtStartup(),
    );
  },

  setLaunchAtStartup(enabled: boolean): Promise<StartupStateDto> {
    return invokeIpc("set_launch_at_startup", { enabled }, () =>
      mockBackend.setLaunchAtStartup(enabled),
    );
  },

  evalTestField(input: TestFieldInput): Promise<TestFieldResult> {
    return invokeIpc("eval_test_field", { input }, () =>
      mockBackend.evalTestField(input),
    );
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
  ): Promise<{ text: string; ledgerUpdated: boolean }> {
    return invokeIpc(
      "accept_test_field_suggestion",
      { text, suggestion },
      () => mockBackend.acceptTestFieldSuggestion(text, suggestion),
    );
  },
};
