import { useRef, useState, type ChangeEvent } from "react";
import { GlassModal, ToggleSwitch } from "../components/Controls";
import type { SettingsExportDto, StatusDto } from "../ipc/types";

interface PrivacyScreenProps {
  status: StatusDto;
  onToggleLedger: (enabled: boolean) => Promise<void>;
  onExportSettings: () => Promise<SettingsExportDto>;
  onImportSettings: (json: string) => Promise<void>;
  onWipeEverything: () => Promise<void>;
}

export function PrivacyScreen({
  status,
  onToggleLedger,
  onExportSettings,
  onImportSettings,
  onWipeEverything,
}: PrivacyScreenProps) {
  const [exportJson, setExportJson] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [importNotice, setImportNotice] = useState<string | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const [confirmWipeOpen, setConfirmWipeOpen] = useState(false);
  const [wipedNotice, setWipedNotice] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const handleImportFile = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    setImportNotice(null);
    setImportError(null);
    try {
      const text = await file.text();
      await onImportSettings(text);
      setImportNotice(`Imported settings from ${file.name}.`);
    } catch (err) {
      setImportError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleExport = async () => {
    try {
      const data = await onExportSettings();
      setExportJson(JSON.stringify(data, null, 2));
      setCopied(false);
    } catch {
      // Errors surface via App's IPC error banner.
    }
  };

  const handleCopy = async () => {
    if (!exportJson) return;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(exportJson);
        setCopied(true);
      }
    } catch {
      // Clipboard access may be blocked in restricted contexts.
    }
  };

  return (
    <section aria-labelledby="privacy-heading">
      <header className="page-header">
        <div>
          <h1 id="privacy-heading" className="heading">
            Privacy &amp; Memory
          </h1>
          <p className="subtitle">
            Inspect exactly what is held in memory right now, export settings, or wipe everything.
          </p>
        </div>
      </header>

      <div className="card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="label" data-testid="memory-readout">
              Right now in memory: the last {status.bufferedChars} characters
            </span>
            <span className="caption">
              Capped at 32 characters and zeroised immediately on every space, Enter, or window switch.
            </span>
          </div>
          <span className="tag mono">{status.bufferedChars} / 32</span>
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="label">
              Network activity: {status.networkActivity ? "detected" : "none"}
            </span>
            <span className="caption">
              No HTTP clients, no telemetry, and strict connect-src &apos;none&apos; policy.
            </span>
          </div>
          <span className="tag">Offline</span>
        </div>

        <ToggleSwitch
          id="priv-ledger-toggle"
          label="RAM-only Ledger"
          description="Opt-in short history of fixes kept strictly in memory and cleared on exit."
          checked={status.ledgerEnabled}
          onChange={(next) => {
            void onToggleLedger(next);
          }}
        />
      </div>

      <div className="card">
        <h2 className="card-title">Backup &amp; restore settings JSON</h2>
        <p className="caption" style={{ marginBottom: "0.75rem" }}>
          Contains only preferences, app rules, personal words, snippets, and never-correct
          rules — zero keystrokes or window titles.
        </p>

        <div className="btn-row">
          <button
            type="button"
            className="btn"
            onClick={() => {
              void handleExport();
            }}
          >
            Preview settings JSON
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => fileInputRef.current?.click()}
          >
            Import settings
          </button>
          <input
            ref={fileInputRef}
            type="file"
            accept="application/json,.json"
            style={{ display: "none" }}
            aria-label="Import settings JSON file"
            onChange={(e) => {
              void handleImportFile(e);
            }}
          />
          {exportJson && (
            <button
              type="button"
              className="btn"
              onClick={() => {
                void handleCopy();
              }}
            >
              {copied ? "Copied" : "Copy JSON"}
            </button>
          )}
        </div>

        {importNotice && (
          <p className="caption" role="status" style={{ marginTop: "0.65rem" }}>
            {importNotice}
          </p>
        )}
        {importError && (
          <div className="notice-banner" role="alert" style={{ marginTop: "0.65rem" }}>
            <span>{importError}</span>
          </div>
        )}

        {exportJson && (
          <pre className="export-pre" data-testid="export-json-preview">
            {exportJson}
          </pre>
        )}
      </div>

      <div className="card">
        <h2 className="card-title">Reset &amp; wipe</h2>
        <p className="caption" style={{ marginBottom: "0.85rem" }}>
          Remove all personal words, snippets, per-app rules, never-correct entries, and
          RAM-only Ledger history immediately.
        </p>

        <button
          type="button"
          className="btn btn-danger"
          onClick={() => setConfirmWipeOpen(true)}
        >
          Forget everything
        </button>

        {wipedNotice && (
          <p className="caption" role="status" style={{ marginTop: "0.75rem" }}>
            All local words, snippets, app rules, and RAM history have been wiped.
          </p>
        )}
      </div>

      <GlassModal
        open={confirmWipeOpen}
        title="Forget everything?"
        description="This permanently removes your personal dictionary, snippets, app rules, never-correct list, and clears the RAM Ledger."
        confirmLabel="Yes, forget everything"
        danger
        onCancel={() => setConfirmWipeOpen(false)}
        onConfirm={() => {
          void onWipeEverything().then(() => {
            setConfirmWipeOpen(false);
            setExportJson(null);
            setWipedNotice(true);
          });
        }}
      />
    </section>
  );
}
