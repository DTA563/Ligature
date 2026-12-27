import { useCountUp } from "../motion";
import type { LedgerEntryDto, StatusDto } from "../ipc/types";

interface TrayFlyoutProps {
  status: StatusDto;
  latestFix: LedgerEntryDto | null;
  onToggleEnabled: () => void;
  onDisableCurrentApp: (exe: string) => void;
  onUndoLastFix: (id: number) => void;
  onOpenSettings: () => void;
}

export function TrayFlyout({
  status,
  latestFix,
  onToggleEnabled,
  onDisableCurrentApp,
  onUndoLastFix,
  onOpenSettings,
}: TrayFlyoutProps) {
  const isPaused = !status.enabled || status.pauseReason !== null;
  const statusDotClass = !status.enabled
    ? "off"
    : status.pauseReason
      ? "paused"
      : "";

  const statusHeadline = !status.enabled
    ? "Paused (Ctrl+Alt+P)"
    : status.pauseReason
      ? status.pauseReason
      : status.mode === "autocorrect"
        ? "Autocorrect active"
        : "Suggest-only active";
  const fixesCount = useCountUp(status.fixesApplied);
  const charsSavedCount = useCountUp(status.charsSaved);

  return (
    <aside className="tray-flyout" aria-label="Ligature tray flyout">
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: "0.5rem",
          marginBottom: "0.5rem",
        }}
      >
        <span className="status-pill">
          <span className={`status-dot ${statusDotClass}`} aria-hidden="true" />
          <span>{statusHeadline}</span>
        </span>
        <span className="mono caption">{status.currentApp ?? "none"}</span>
      </div>

      <p className="caption" style={{ marginBottom: "0.55rem" }}>
        {isPaused
          ? "Typing is untouched right now. Nothing is saved or sent."
          : `Quietly watching boundaries${status.currentApp ? ` in ${status.currentApp}` : ""}. 0 characters stored.`}
      </p>

      <div className="flyout-metrics caption tabular-nums" style={{ marginBottom: "0.75rem" }}>
        <span>{fixesCount.toLocaleString()} fixes</span>
        <span aria-hidden="true">&middot;</span>
        <span>{charsSavedCount.toLocaleString()} chars saved</span>
        <span aria-hidden="true">&middot;</span>
        <span>0 B logged</span>
      </div>

      <div style={{ display: "flex", flexDirection: "column", gap: "0.45rem" }}>
        <button type="button" className="btn btn-sm" onClick={onToggleEnabled}>
          {status.enabled ? "Pause Ligature (Ctrl+Alt+P)" : "Resume Ligature (Ctrl+Alt+P)"}
        </button>

        <button
          type="button"
          className="btn btn-sm"
          disabled={!status.currentApp}
          onClick={() => {
            if (status.currentApp) {
              onDisableCurrentApp(status.currentApp);
            }
          }}
        >
          {status.currentApp ? `Turn off for ${status.currentApp}` : "No active app"}
        </button>

        <button
          type="button"
          className="btn btn-sm"
          disabled={!latestFix}
          onClick={() => {
            if (latestFix) onUndoLastFix(latestFix.id);
          }}
        >
          {latestFix
            ? `Undo last fix (${latestFix.original} → ${latestFix.replacement})`
            : "Undo last fix (none yet)"}
        </button>

        <button
          type="button"
          className="btn btn-primary btn-sm"
          onClick={onOpenSettings}
        >
          Open Settings
        </button>
      </div>
    </aside>
  );
}
