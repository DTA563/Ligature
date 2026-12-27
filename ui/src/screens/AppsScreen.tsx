import { useState, type FormEvent } from "react";
import { SegmentedControl } from "../components/Controls";
import type { AppMode, AppRuleDto } from "../ipc/types";

interface AppsScreenProps {
  apps: AppRuleDto[];
  recentApps?: string[];
  onSetMode: (exe: string, mode: AppMode) => Promise<void>;
  onRemoveRule: (exe: string) => Promise<void>;
}

export function AppsScreen({
  apps,
  recentApps = [],
  onSetMode,
  onRemoveRule,
}: AppsScreenProps) {
  const [search, setSearch] = useState("");
  const [newExe, setNewExe] = useState("");
  const [newMode, setNewMode] = useState<AppMode>("suggestOnly");

  const filteredApps = apps.filter((rule) =>
    rule.exe.toLowerCase().includes(search.trim().toLowerCase()),
  );

  const handleAdd = async (event: FormEvent) => {
    event.preventDefault();
    const cleaned = newExe.trim().toLowerCase();
    if (!cleaned) return;
    await onSetMode(cleaned, newMode);
    setNewExe("");
  };

  return (
    <section aria-labelledby="apps-heading">
      <header className="page-header">
        <div>
          <h1 id="apps-heading" className="heading">
            Apps
          </h1>
          <p className="subtitle">
            Control where Ligature stays off, shows Suggestions, or applies Autocorrect.
          </p>
        </div>
      </header>

      <div className="card">
        <h2 className="card-title">Built-in safety boundaries</h2>
        <p className="caption">
          Password fields, password managers, terminals, IDEs, elevated windows, remote
          desktop sessions, and fullscreen games stay off automatically. Unknown apps
          default to Suggest-only.
        </p>
      </div>

      <div className="card">
        <h2 className="card-title">Add app rule</h2>
        <form className="inline-form" onSubmit={(e) => void handleAdd(e)}>
          <div className="field-group">
            <label htmlFor="new-app-exe" className="label">
              Executable name
            </label>
            <input
              id="new-app-exe"
              type="text"
              className="input mono"
              placeholder="e.g. obsidian.exe"
              value={newExe}
              onChange={(e) => setNewExe(e.target.value)}
            />
          </div>

          <div className="field-group" style={{ flex: "0 0 auto" }}>
            <span className="label">Initial mode</span>
            <SegmentedControl<AppMode>
              label="Initial mode for new app rule"
              value={newMode}
              options={[
                { value: "off", label: "Off" },
                { value: "suggestOnly", label: "Suggest" },
                { value: "autocorrect", label: "Autocorrect" },
              ]}
              onChange={setNewMode}
            />
          </div>

          <button type="submit" className="btn btn-primary">
            Add app rule
          </button>
        </form>

        {recentApps.length > 0 && (
          <div style={{ marginTop: "0.85rem" }}>
            <span className="caption" style={{ display: "block", marginBottom: "0.4rem" }}>
              Recent apps (RAM-only, executable names only)
            </span>
            <div className="chip-list" role="group" aria-label="Recent apps">
              {recentApps.map((exe) => (
                <button
                  key={exe}
                  type="button"
                  className="word-chip mono"
                  style={{ cursor: "pointer" }}
                  onClick={() => setNewExe(exe)}
                >
                  {exe}
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      <div className="card">
        <div className="field-group">
          <label htmlFor="apps-search" className="label">
            Search per-app rules
          </label>
          <input
            id="apps-search"
            type="search"
            className="input"
            placeholder="Filter by executable (e.g. notepad.exe, code.exe)..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>

        {filteredApps.length > 0 ? (
          <ul className="item-list" aria-label="Per-app rules">
            {filteredApps.map((rule) => (
              <li key={rule.exe} className="item-row">
                <span className="mono" style={{ fontWeight: 600 }}>
                  {rule.exe}
                </span>
                <div className="btn-row">
                  <SegmentedControl<AppMode>
                    label={`Mode for ${rule.exe}`}
                    value={rule.mode}
                    options={[
                      { value: "off", label: "Off" },
                      { value: "suggestOnly", label: "Suggest" },
                      { value: "autocorrect", label: "Autocorrect" },
                    ]}
                    onChange={(mode) => {
                      void onSetMode(rule.exe, mode);
                    }}
                  />
                  <button
                    type="button"
                    className="btn btn-sm"
                    aria-label={`Remove rule for ${rule.exe}`}
                    onClick={() => {
                      void onRemoveRule(rule.exe);
                    }}
                  >
                    Remove
                  </button>
                </div>
              </li>
            ))}
          </ul>
        ) : (
          <p className="caption">No matching app rules.</p>
        )}
      </div>
    </section>
  );
}
