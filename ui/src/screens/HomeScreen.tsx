import { useState } from "react";
import { TestFieldBox } from "../components/TestFieldBox";
import { ToggleSwitch } from "../components/Controls";
import { TrayFlyout } from "../components/TrayFlyout";
import { useCountUp } from "../motion";
import type {
  EngineOptionsDto,
  LedgerEntryDto,
  StatusDto,
  UserWordDto,
} from "../ipc/types";

interface HomeScreenProps {
  status: StatusDto;
  options: EngineOptionsDto;
  ledger: LedgerEntryDto[];
  words: UserWordDto[];
  onToggleEnabled: (enabled: boolean) => Promise<void>;
  onToggleLedger: (enabled: boolean) => Promise<void>;
  onUndoLedgerEntry: (id: number) => Promise<void>;
  onPromoteKeptWord: (word: string) => Promise<void>;
  onDisableCurrentApp: (exe: string) => Promise<void>;
  onRefreshState: () => Promise<void>;
  onAfterBufferChange: (bufferedChars: number) => void;
}

function formatPauseMessage(pauseReason: string | null): string | null {
  if (!pauseReason) return null;
  if (pauseReason.toLowerCase().includes("password")) {
    return "Paused here — passwords stay private";
  }
  return `Paused here — ${pauseReason}`;
}

export function HomeScreen({
  status,
  options,
  ledger,
  words,
  onToggleEnabled,
  onToggleLedger,
  onUndoLedgerEntry,
  onPromoteKeptWord,
  onDisableCurrentApp,
  onRefreshState,
  onAfterBufferChange,
}: HomeScreenProps) {
  const [showFlyoutPreview, setShowFlyoutPreview] = useState(false);

  const pauseNotice = formatPauseMessage(status.pauseReason);
  const latestFix = ledger.find((entry) => entry.kind === "fixed") ?? null;
  const savedWords = new Set(words.map((w) => w.word.toLowerCase()));
  const fixesCount = useCountUp(status.fixesApplied);
  const charsSavedCount = useCountUp(status.charsSaved);
  const dictWordsCount = useCountUp(status.dictionaryWords);

  return (
    <section aria-labelledby="home-heading">
      <header className="page-header">
        <div>
          <h1 id="home-heading" className="heading">
            Home &amp; Ledger
          </h1>
          <p className="subtitle">
            Active status, live offline Test field, and your optional RAM-only Ledger.
          </p>
        </div>
        <span className="tag mono">{options.hotkey}</span>
      </header>

      {pauseNotice && (
        <div className="notice-banner" role="status">
          <span>{pauseNotice}</span>
          {status.currentApp && <span className="mono caption">{status.currentApp}</span>}
        </div>
      )}

      <div className="impact-strip" aria-label="Session impact">
        <div className="impact-tile">
          <span className="impact-value tabular-nums">{fixesCount.toLocaleString()}</span>
          <span className="caption">Fixes applied</span>
        </div>
        <div className="impact-tile">
          <span className="impact-value tabular-nums">{charsSavedCount.toLocaleString()}</span>
          <span className="caption">Keystrokes saved</span>
        </div>
        <div className="impact-tile">
          <span className="impact-value tabular-nums">{dictWordsCount.toLocaleString()}</span>
          <span className="caption">Offline words</span>
        </div>
        <div className="impact-tile">
          <span className="impact-value tabular-nums">0 B</span>
          <span className="caption">Written to disk</span>
        </div>
      </div>

      <div className="card">
        <ToggleSwitch
          id="home-enabled-toggle"
          label="Typing assistance"
          description={`Global toggle (${options.hotkey}). Currently ${
            status.enabled
              ? status.mode === "autocorrect"
                ? status.currentApp
                  ? `Autocorrect in ${status.currentApp}`
                  : "Autocorrect active"
                : status.currentApp
                  ? `Suggest-only in ${status.currentApp}`
                  : "Suggest-only active"
              : "paused everywhere"
          }.`}
          checked={status.enabled}
          onChange={(next) => {
            void onToggleEnabled(next);
          }}
        />
        <div className="btn-row" style={{ marginTop: "0.75rem" }}>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => setShowFlyoutPreview((prev) => !prev)}
          >
            {showFlyoutPreview ? "Hide tray flyout preview" : "Preview tray flyout"}
          </button>
        </div>
      </div>

      {showFlyoutPreview && (
        <div className="tray-flyout-reveal" style={{ marginBottom: "1.15rem" }}>
          <TrayFlyout
            status={status}
            latestFix={latestFix}
            onToggleEnabled={() => {
              void onToggleEnabled(!status.enabled);
            }}
            onDisableCurrentApp={(exe) => {
              void onDisableCurrentApp(exe);
            }}
            onUndoLastFix={(id) => {
              void onUndoLedgerEntry(id);
            }}
            onOpenSettings={() => setShowFlyoutPreview(false)}
          />
        </div>
      )}

      <TestFieldBox
        suggestOnlyGlobal={options.suggestOnlyGlobal}
        enabled={status.enabled}
        onAfterChange={(buffered) => {
          onAfterBufferChange(buffered);
          void onRefreshState();
        }}
      />

      <div className="card" aria-labelledby="ledger-heading">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "0.5rem",
            marginBottom: "0.4rem",
          }}
        >
          <h2 id="ledger-heading" className="card-title" style={{ margin: 0 }}>
            RAM-only Ledger
          </h2>
          <span className="tag">Cleared on exit</span>
        </div>

        <ToggleSwitch
          id="home-ledger-toggle"
          label="Keep a short list of recent fixes in memory"
          description="Off by default. Holds at most 50 entries in RAM and wipes immediately when turned off or closed."
          checked={status.ledgerEnabled}
          onChange={(next) => {
            void onToggleLedger(next);
          }}
        />

        {status.ledgerEnabled ? (
          ledger.length > 0 ? (
            <ul className="item-list" aria-label="Recent fixes ledger">
              {ledger.map((entry) => (
                <li key={entry.id} className="item-row">
                  <div>
                    <div className="ledger-diff">
                      {entry.kind === "fixed" ? (
                        <>
                          <del className="ledger-del">{entry.original}</del>
                          <span aria-hidden="true">→</span>
                          <span className="ledger-ins">{entry.replacement}</span>
                        </>
                      ) : (
                        <span className="ledger-kept">
                          Kept &ldquo;{entry.original}&rdquo;
                        </span>
                      )}
                    </div>
                    <div className="caption">
                      <span className="mono">{entry.appId}</span> &bull;{" "}
                      <span>{entry.timestampLabel}</span>
                    </div>
                  </div>
                  {entry.kind === "fixed" ? (
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => {
                        void onUndoLedgerEntry(entry.id);
                      }}
                    >
                      Undo
                    </button>
                  ) : savedWords.has(entry.original.toLowerCase()) ? (
                    <span className="tag">Saved</span>
                  ) : (
                    <button
                      type="button"
                      className="btn btn-sm"
                      aria-label={`Save ${entry.original} to personal dictionary`}
                      onClick={() => {
                        void onPromoteKeptWord(entry.original);
                      }}
                    >
                      Keep forever
                    </button>
                  )}
                </li>
              ))}
            </ul>
          ) : (
            <p className="caption" style={{ marginTop: "0.6rem" }}>
              No recent fixes yet. Try typing <span className="mono">teh </span> in
              the Test field above.
            </p>
          )
        ) : (
          <p className="caption" style={{ marginTop: "0.6rem" }}>
            Ledger is off — fixes leave zero history even in RAM.
          </p>
        )}
      </div>
    </section>
  );
}
