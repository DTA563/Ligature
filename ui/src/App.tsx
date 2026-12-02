import { useCallback, useEffect, useState, type KeyboardEvent } from "react";
import { ContrastView } from "./components/ContrastView";
import { OnboardingWizard } from "./components/OnboardingWizard";
import { StandalonePillView } from "./components/Pill";
import { TrayFlyout } from "./components/TrayFlyout";
import { ipcClient } from "./ipc/client";
import type {
  AppMode,
  AppRuleDto,
  EngineOptionsDto,
  LedgerEntryDto,
  SnippetDto,
  StatusDto,
  UserWordDto,
} from "./ipc/types";
import { AboutScreen } from "./screens/AboutScreen";
import { AppsScreen } from "./screens/AppsScreen";
import { BehaviourScreen } from "./screens/BehaviourScreen";
import { DictionaryScreen } from "./screens/DictionaryScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { PrivacyScreen } from "./screens/PrivacyScreen";

type NavTab = "home" | "apps" | "dictionary" | "behaviour" | "privacy" | "about";

const NAV_ITEMS: { id: NavTab; label: string }[] = [
  { id: "home", label: "Home & Ledger" },
  { id: "apps", label: "Apps" },
  { id: "dictionary", label: "Dictionary" },
  { id: "behaviour", label: "Behaviour" },
  { id: "privacy", label: "Privacy" },
  { id: "about", label: "About" },
];

const ONBOARDING_STORAGE_KEY = "ligature.onboardingDone";

function readInitialOnboarding(): boolean {
  try {
    return window.localStorage.getItem(ONBOARDING_STORAGE_KEY) !== "1";
  } catch {
    return true;
  }
}

function writeOnboardingDone(done: boolean): void {
  try {
    if (done) {
      window.localStorage.setItem(ONBOARDING_STORAGE_KEY, "1");
    } else {
      window.localStorage.removeItem(ONBOARDING_STORAGE_KEY);
    }
  } catch {
    // Ignore storage unavailability in restricted contexts.
  }
}

const DEFAULT_STATUS: StatusDto = {
  enabled: true,
  autocorrectEnabled: true,
  mode: "autocorrect",
  currentApp: "notepad.exe",
  pauseReason: null,
  bufferedChars: 0,
  networkActivity: false,
  ledgerEnabled: false,
  dictionaryWords: 48934,
};

const DEFAULT_OPTIONS: EngineOptionsDto = {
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
};

function StandaloneTrayRoute() {
  const [status, setStatus] = useState<StatusDto>(DEFAULT_STATUS);
  const [ledger, setLedger] = useState<LedgerEntryDto[]>([]);

  const refresh = useCallback(async () => {
    const [nextStatus, nextLedger] = await Promise.all([
      ipcClient.getStatus(),
      ipcClient.getLedger(),
    ]);
    setStatus(nextStatus);
    setLedger(nextLedger);
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const latestFix = ledger.find((entry) => entry.kind === "fixed") ?? null;

  return (
    <div className="tray-standalone-wrap">
      <TrayFlyout
        status={status}
        latestFix={latestFix}
        onToggleEnabled={() => {
          void ipcClient.setEnabled(!status.enabled).then(setStatus);
        }}
        onDisableCurrentApp={(exe) => {
          void ipcClient.setMode(exe, "off").then(() => refresh());
        }}
        onUndoLastFix={(id) => {
          void ipcClient.undoLedgerEntry(id).then(setLedger);
        }}
        onOpenSettings={() => {
          const url = new URL(window.location.href);
          url.searchParams.delete("view");
          window.location.assign(url.toString());
        }}
      />
    </div>
  );
}

export function App() {
  const params = new URLSearchParams(window.location.search);
  const view = params.get("view");

  const [activeTab, setActiveTab] = useState<NavTab>("home");
  const [showOnboarding, setShowOnboarding] = useState<boolean>(
    readInitialOnboarding,
  );
  const [status, setStatus] = useState<StatusDto>(DEFAULT_STATUS);
  const [options, setOptions] = useState<EngineOptionsDto>(DEFAULT_OPTIONS);
  const [apps, setApps] = useState<AppRuleDto[]>([]);
  const [words, setWords] = useState<UserWordDto[]>([]);
  const [snippets, setSnippets] = useState<SnippetDto[]>([]);
  const [ledger, setLedger] = useState<LedgerEntryDto[]>([]);

  const refreshAll = useCallback(async () => {
    const [nextStatus, nextOptions, nextApps, nextWords, nextSnippets, nextLedger] =
      await Promise.all([
        ipcClient.getStatus(),
        ipcClient.getOptions(),
        ipcClient.listApps(),
        ipcClient.listWords(),
        ipcClient.listSnippets(),
        ipcClient.getLedger(),
      ]);
    setStatus(nextStatus);
    setOptions(nextOptions);
    setApps(nextApps);
    setWords(nextWords);
    setSnippets(nextSnippets);
    setLedger(nextLedger);
  }, []);

  useEffect(() => {
    if (view === "pill" || view === "tray" || view === "contrast") {
      if (view === "pill") {
        document.body.classList.add("overlay-transparent");
      }
      return;
    }
    document.body.classList.remove("overlay-transparent");
    void refreshAll();
  }, [view, refreshAll]);

  useEffect(() => {
    const root = document.documentElement;
    if (options.theme === "system") {
      root.removeAttribute("data-theme");
    } else {
      root.setAttribute("data-theme", options.theme);
    }
    root.classList.toggle("dyslexia-mode", options.dyslexiaFont);
  }, [options.theme, options.dyslexiaFont]);

  useEffect(() => {
    const onGlobalKey = (event: globalThis.KeyboardEvent) => {
      if (event.ctrlKey && event.altKey && event.key.toLowerCase() === "p") {
        event.preventDefault();
        void ipcClient.setEnabled(!status.enabled).then(setStatus);
      }
    };
    window.addEventListener("keydown", onGlobalKey);
    return () => window.removeEventListener("keydown", onGlobalKey);
  }, [status.enabled]);

  if (view === "pill") {
    return <StandalonePillView />;
  }
  if (view === "tray") {
    return <StandaloneTrayRoute />;
  }
  if (view === "contrast") {
    return <ContrastView />;
  }

  const completeOnboarding = () => {
    writeOnboardingDone(true);
    setShowOnboarding(false);
  };

  const handleUpdateOptions = async (next: EngineOptionsDto) => {
    const updated = await ipcClient.setEngineOptions(next);
    setOptions(updated);
    const nextStatus = await ipcClient.getStatus();
    setStatus(nextStatus);
  };

  const handleToggleEnabled = async (enabled: boolean) => {
    const nextStatus = await ipcClient.setEnabled(enabled);
    setStatus(nextStatus);
  };

  const handleEnableEverywhere = async () => {
    await handleToggleEnabled(true);
    completeOnboarding();
  };

  const handleNavKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const delta = event.key === "ArrowDown" ? 1 : -1;
    const nextIndex = (index + delta + NAV_ITEMS.length) % NAV_ITEMS.length;
    setActiveTab(NAV_ITEMS[nextIndex].id);
  };

  if (showOnboarding) {
    return (
      <OnboardingWizard
        options={options}
        onUpdateOptions={handleUpdateOptions}
        onEnableEverywhere={handleEnableEverywhere}
        onFinishTour={completeOnboarding}
      />
    );
  }

  const statusDotClass = !status.enabled
    ? "off"
    : status.pauseReason
      ? "paused"
      : "";

  return (
    <div className="app-layout">
      <aside className="sidebar" aria-label="Settings navigation">
        <div>
          <div className="brand">
            <div className="brand-mark">Ligature</div>
            <div className="brand-tagline">Paper &amp; ink, offline</div>
          </div>

          <nav className="nav-list" aria-label="Primary sections" style={{ marginTop: "0.75rem" }}>
            {NAV_ITEMS.map((item, idx) => (
              <button
                key={item.id}
                type="button"
                className="nav-item"
                aria-current={activeTab === item.id ? "page" : undefined}
                onClick={() => setActiveTab(item.id)}
                onKeyDown={(e) => handleNavKeyDown(e, idx)}
              >
                <span>{item.label}</span>
              </button>
            ))}
          </nav>
        </div>

        <div className="sidebar-footer">
          <div className="status-pill">
            <span className={`status-dot ${statusDotClass}`} aria-hidden="true" />
            <span>
              {!status.enabled
                ? "Paused"
                : status.pauseReason
                  ? status.pauseReason
                  : "Active offline"}
            </span>
          </div>
          <span className="caption">0 characters stored</span>
        </div>
      </aside>

      <main className="main-pane">
        {activeTab === "home" && (
          <HomeScreen
            status={status}
            options={options}
            ledger={ledger}
            onToggleEnabled={handleToggleEnabled}
            onToggleLedger={async (enabled) => {
              const nextLedger = await ipcClient.setLedgerEnabled(enabled);
              setLedger(nextLedger);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
            onUndoLedgerEntry={async (id) => {
              const nextLedger = await ipcClient.undoLedgerEntry(id);
              setLedger(nextLedger);
            }}
            onDisableCurrentApp={async (exe) => {
              const nextApps = await ipcClient.setMode(exe, "off");
              setApps(nextApps);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
            onRefreshState={refreshAll}
            onAfterBufferChange={(bufferedChars) => {
              setStatus((prev) => ({ ...prev, bufferedChars }));
            }}
          />
        )}

        {activeTab === "apps" && (
          <AppsScreen
            apps={apps}
            onSetMode={async (exe: string, mode: AppMode) => {
              const nextApps = await ipcClient.setMode(exe, mode);
              setApps(nextApps);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
            onRemoveRule={async (exe: string) => {
              const nextApps = await ipcClient.removeAppRule(exe);
              setApps(nextApps);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
          />
        )}

        {activeTab === "dictionary" && (
          <DictionaryScreen
            words={words}
            snippets={snippets}
            options={options}
            onAddWord={async (word) => {
              const nextWords = await ipcClient.addWord(word, "personal");
              setWords(nextWords);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
            onRemoveWord={async (word) => {
              const nextWords = await ipcClient.removeWord(word);
              setWords(nextWords);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
            onUpsertSnippet={async (snippet) => {
              const nextSnippets = await ipcClient.upsertSnippet(snippet);
              setSnippets(nextSnippets);
            }}
            onRemoveSnippet={async (trigger) => {
              const nextSnippets = await ipcClient.removeSnippet(trigger);
              setSnippets(nextSnippets);
            }}
            onUpdateOptions={handleUpdateOptions}
          />
        )}

        {activeTab === "behaviour" && (
          <BehaviourScreen
            options={options}
            onUpdateOptions={handleUpdateOptions}
          />
        )}

        {activeTab === "privacy" && (
          <PrivacyScreen
            status={status}
            onToggleLedger={async (enabled) => {
              const nextLedger = await ipcClient.setLedgerEnabled(enabled);
              setLedger(nextLedger);
              const nextStatus = await ipcClient.getStatus();
              setStatus(nextStatus);
            }}
            onExportSettings={() => ipcClient.exportSettingsJson()}
            onWipeEverything={async () => {
              await ipcClient.wipeEverything();
              writeOnboardingDone(false);
              await refreshAll();
            }}
          />
        )}

        {activeTab === "about" && (
          <AboutScreen
            dictionaryWords={status.dictionaryWords}
            onReplayOnboarding={() => {
              writeOnboardingDone(false);
              setShowOnboarding(true);
            }}
          />
        )}
      </main>
    </div>
  );
}

export default App;
