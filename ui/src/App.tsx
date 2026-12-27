import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ContrastView } from "./components/ContrastView";
import { OnboardingWizard } from "./components/OnboardingWizard";
import { InkRibbon } from "./components/InkRibbon";
import { StandalonePillView } from "./components/Pill";
import { TrayFlyout } from "./components/TrayFlyout";
import { ipcClient } from "./ipc/client";
import type {
  AppMode,
  AppRuleDto,
  EngineOptionsDto,
  LedgerEntryDto,
  SnippetDto,
  StartupStateDto,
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
  dictionaryWords: 65523,
  fixesApplied: 0,
  charsSaved: 0,
  recentApps: [],
};

const DEFAULT_OPTIONS: EngineOptionsDto = {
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
};

const DEFAULT_STARTUP_STATE: StartupStateDto = {
  enabled: false,
  supported: true,
  disabledByUserOrPolicy: false,
  kind: "registryRun",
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
  const [startupState, setStartupState] = useState<StartupStateDto>(
    DEFAULT_STARTUP_STATE,
  );
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [statusPulse, setStatusPulse] = useState(false);
  const lastFixesRef = useRef(0);
  const navRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const optionsChainRef = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    if (status.fixesApplied > lastFixesRef.current) {
      setStatusPulse(true);
    }
    lastFixesRef.current = status.fixesApplied;
  }, [status.fixesApplied]);

  const reportError = useCallback((err: unknown) => {
    const message =
      err instanceof Error ? err.message : typeof err === "string" ? err : "Unexpected IPC error";
    setErrorBanner(message);
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const [
        nextStatus,
        nextOptions,
        nextApps,
        nextWords,
        nextSnippets,
        nextLedger,
        nextStartup,
      ] = await Promise.all([
        ipcClient.getStatus(),
        ipcClient.getOptions(),
        ipcClient.listApps(),
        ipcClient.listWords(),
        ipcClient.listSnippets(),
        ipcClient.getLedger(),
        ipcClient.getLaunchAtStartup(),
      ]);
      setStatus(nextStatus);
      setOptions(nextOptions);
      setApps(nextApps);
      setWords(nextWords);
      setSnippets(nextSnippets);
      setLedger(nextLedger);
      setStartupState(nextStartup);
    } catch (err) {
      reportError(err);
    }
  }, [reportError]);

  useEffect(() => {
    if (view === "pill" || view === "tray" || view === "contrast") {
      if (view === "pill") {
        document.body.classList.add("overlay-transparent");
      }
      return;
    }
    document.body.classList.remove("overlay-transparent");
    void refreshAll();
    if (!ipcClient.isMockMode()) {
      void ipcClient
        .getOnboardingCompleted()
        .then((done) => setShowOnboarding(!done))
        .catch(reportError);
    }
  }, [view, refreshAll, reportError]);

  useEffect(() => {
    if (view === "pill" || view === "contrast") return;
    const onRuntimeSync = () => {
      void refreshAll();
    };
    const onVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        void refreshAll();
      }
    };
    window.addEventListener("ligature:status", onRuntimeSync);
    window.addEventListener("focus", onRuntimeSync);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      window.removeEventListener("ligature:status", onRuntimeSync);
      window.removeEventListener("focus", onRuntimeSync);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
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
    // Native Windows desktop registers `Ctrl+Alt+P` globally via Win32 `RegisterHotKey`.
    if (!ipcClient.isMockMode()) return;
    const onGlobalKey = (event: globalThis.KeyboardEvent) => {
      if (event.ctrlKey && event.altKey && event.key.toLowerCase() === "p") {
        event.preventDefault();
        void ipcClient.setEnabled(!status.enabled).then(setStatus).catch(reportError);
      }
    };
    window.addEventListener("keydown", onGlobalKey);
    return () => window.removeEventListener("keydown", onGlobalKey);
  }, [status.enabled, reportError]);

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
    void ipcClient.setOnboardingCompleted(true).catch(reportError);
  };

  const handleUpdateOptions = (next: EngineOptionsDto): Promise<void> => {
    const run = optionsChainRef.current.then(async () => {
      try {
        const updated = await ipcClient.setEngineOptions(next);
        setOptions(updated);
        const nextStatus = await ipcClient.getStatus();
        setStatus(nextStatus);
        setErrorBanner(null);
      } catch (err) {
        reportError(err);
      }
    });
    optionsChainRef.current = run;
    return run;
  };

  const handleToggleEnabled = async (enabled: boolean) => {
    try {
      const nextStatus = await ipcClient.setEnabled(enabled);
      setStatus(nextStatus);
      setErrorBanner(null);
    } catch (err) {
      reportError(err);
    }
  };

  const handleToggleStartup = async (enabled: boolean) => {
    try {
      const nextStartup = await ipcClient.setLaunchAtStartup(enabled);
      setStartupState(nextStartup);
      setErrorBanner(null);
    } catch (err) {
      reportError(err);
    }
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
    navRefs.current[nextIndex]?.focus();
  };

  if (showOnboarding) {
    return (
      <OnboardingWizard
        options={options}
        startupState={startupState}
        onUpdateOptions={handleUpdateOptions}
        onToggleStartup={handleToggleStartup}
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
            <div className="brand-mark">
              <InkRibbon width={28} height={16} />
              <span>Ligature</span>
            </div>
            <div className="brand-tagline">Paper &amp; ink, offline</div>
          </div>

          <nav className="nav-list" aria-label="Primary sections" style={{ marginTop: "0.75rem" }}>
            {NAV_ITEMS.map((item, idx) => (
              <button
                key={item.id}
                ref={(el) => {
                  navRefs.current[idx] = el;
                }}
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
            <span
              className={`status-dot ${statusDotClass} ${statusPulse ? "is-pulse" : ""}`}
              aria-hidden="true"
              onAnimationEnd={() => setStatusPulse(false)}
            />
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
        {errorBanner && (
          <div className="notice-banner" role="alert">
            <span>{errorBanner}</span>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => setErrorBanner(null)}
            >
              Dismiss
            </button>
          </div>
        )}

        <div key={activeTab} className="screen-stage">
        {activeTab === "home" && (
          <HomeScreen
            status={status}
            options={options}
            ledger={ledger}
            words={words}
            onToggleEnabled={handleToggleEnabled}
            onToggleLedger={async (enabled) => {
              try {
                const nextLedger = await ipcClient.setLedgerEnabled(enabled);
                setLedger(nextLedger);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
            onUndoLedgerEntry={async (id) => {
              try {
                const nextLedger = await ipcClient.undoLedgerEntry(id);
                setLedger(nextLedger);
              } catch (err) {
                reportError(err);
              }
            }}
            onPromoteKeptWord={async (word) => {
              try {
                const nextWords = await ipcClient.addWord(word, "personal");
                setWords(nextWords);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
            onDisableCurrentApp={async (exe) => {
              try {
                const nextApps = await ipcClient.setMode(exe, "off");
                setApps(nextApps);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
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
            recentApps={status.recentApps}
            onSetMode={async (exe: string, mode: AppMode) => {
              try {
                const nextApps = await ipcClient.setMode(exe, mode);
                setApps(nextApps);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
            onRemoveRule={async (exe: string) => {
              try {
                const nextApps = await ipcClient.removeAppRule(exe);
                setApps(nextApps);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
          />
        )}

        {activeTab === "dictionary" && (
          <DictionaryScreen
            words={words}
            snippets={snippets}
            options={options}
            onAddWord={async (word) => {
              try {
                const nextWords = await ipcClient.addWord(word, "personal");
                setWords(nextWords);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
            onRemoveWord={async (word) => {
              try {
                const nextWords = await ipcClient.removeWord(word);
                setWords(nextWords);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
            onUpsertSnippet={async (snippet) => {
              try {
                const nextSnippets = await ipcClient.upsertSnippet(snippet);
                setSnippets(nextSnippets);
              } catch (err) {
                reportError(err);
              }
            }}
            onRemoveSnippet={async (trigger) => {
              try {
                const nextSnippets = await ipcClient.removeSnippet(trigger);
                setSnippets(nextSnippets);
              } catch (err) {
                reportError(err);
              }
            }}
            onUpsertSnippetsBatch={async (batch) => {
              try {
                const count = await ipcClient.upsertSnippetsBatch(batch);
                const nextSnippets = await ipcClient.listSnippets();
                setSnippets(nextSnippets);
                return count;
              } catch (err) {
                reportError(err);
                return 0;
              }
            }}
            onRemoveSnippetsBatch={async (triggers) => {
              try {
                const count = await ipcClient.removeSnippetsBatch(triggers);
                const nextSnippets = await ipcClient.listSnippets();
                setSnippets(nextSnippets);
                return count;
              } catch (err) {
                reportError(err);
                return 0;
              }
            }}
            onUpdateOptions={handleUpdateOptions}
          />
        )}

        {activeTab === "behaviour" && (
          <BehaviourScreen
            options={options}
            startupState={startupState}
            onUpdateOptions={handleUpdateOptions}
            onToggleStartup={handleToggleStartup}
          />
        )}

        {activeTab === "privacy" && (
          <PrivacyScreen
            status={status}
            onToggleLedger={async (enabled) => {
              try {
                const nextLedger = await ipcClient.setLedgerEnabled(enabled);
                setLedger(nextLedger);
                const nextStatus = await ipcClient.getStatus();
                setStatus(nextStatus);
              } catch (err) {
                reportError(err);
              }
            }}
            onExportSettings={() => ipcClient.exportSettingsJson()}
            onImportSettings={async (json) => {
              await ipcClient.importSettingsJson(json);
              await refreshAll();
            }}
            onWipeEverything={async () => {
              try {
                await ipcClient.wipeEverything();
                writeOnboardingDone(false);
                await refreshAll();
              } catch (err) {
                reportError(err);
              }
            }}
          />
        )}

        {activeTab === "about" && (
          <AboutScreen
            dictionaryWords={status.dictionaryWords}
            onReplayOnboarding={() => {
              writeOnboardingDone(false);
              setShowOnboarding(true);
              void ipcClient.setOnboardingCompleted(false).catch(reportError);
            }}
          />
        )}
        </div>
      </main>
    </div>
  );
}

export default App;
