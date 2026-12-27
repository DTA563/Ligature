import { useState } from "react";
import type { EngineOptionsDto, StartupStateDto, Strength } from "../ipc/types";
import { SegmentedControl, ToggleSwitch } from "./Controls";
import { InkRibbon } from "./InkRibbon";
import { TestFieldBox } from "./TestFieldBox";

interface OnboardingWizardProps {
  options: EngineOptionsDto;
  startupState: StartupStateDto;
  onUpdateOptions: (next: EngineOptionsDto) => Promise<void>;
  onToggleStartup: (enabled: boolean) => Promise<void>;
  onEnableEverywhere: () => Promise<void>;
  onFinishTour: () => void;
}

export function OnboardingWizard({
  options,
  startupState,
  onUpdateOptions,
  onToggleStartup,
  onEnableEverywhere,
  onFinishTour,
}: OnboardingWizardProps) {
  const [step, setStep] = useState<"consent" | "sandbox">("consent");

  return (
    <main className="onboarding-wrap">
      <div className="onboarding-shell">
        <p className="step-indicator">
          {step === "consent" ? "Step 1 of 2 — Privacy promise" : "Step 2 of 2 — Try it in 60 seconds"}
        </p>

        {step === "consent" ? (
          <section key="consent" className="card onboarding-step" aria-labelledby="onboarding-title">
            <div style={{ marginBottom: "0.5rem", color: "var(--indigo)" }}>
              <InkRibbon width={52} height={28} />
            </div>
            <h1 id="onboarding-title" className="heading">
              I fix small typing mistakes in any app. Here&apos;s exactly what I do — and don&apos;t.
            </h1>
            <p className="subtitle" style={{ marginBottom: "1rem" }}>
              I read keystrokes only to fix words. I never save or send them.
            </p>

            <div className="card-subtle" style={{ marginBottom: "1.25rem" }}>
              <ul style={{ margin: 0, paddingLeft: "1.2rem" }}>
                <li>Zero disk logging and zero network requests in v1.</li>
                <li>Password fields, terminals, IDEs, and elevated windows stay untouched.</li>
                <li>
                  Press <span className="mono">{options.hotkey}</span> at any moment to pause everywhere.
                </li>
              </ul>
            </div>

            <div className="btn-row">
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setStep("sandbox")}
              >
                Try it first
              </button>
              <button
                type="button"
                className="btn"
                onClick={() => {
                  void onEnableEverywhere();
                }}
              >
                Enable everywhere
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={onFinishTour}
              >
                Skip to Settings
              </button>
            </div>
          </section>
        ) : (
          <div key="sandbox" className="onboarding-step">
            <header style={{ marginBottom: "1rem" }}>
              <h1 className="heading">Try Ligature locally</h1>
              <p className="subtitle">
                Everything below runs offline inside this window. Tune how quiet or eager you want fixes.
              </p>
            </header>

            <TestFieldBox suggestOnlyGlobal={options.suggestOnlyGlobal} />

            <section className="card" aria-label="Quick setup preferences">
              <div className="setting-row">
                <div className="setting-meta">
                  <span className="label">Correction strength</span>
                  <span className="caption">
                    Gentle fixes only obvious typos; Eager catches more transpositions.
                  </span>
                </div>
                <SegmentedControl<Strength>
                  label="Correction strength"
                  value={options.strength}
                  options={[
                    { value: "gentle", label: "Gentle" },
                    { value: "standard", label: "Standard" },
                    { value: "eager", label: "Eager" },
                  ]}
                  onChange={(strength) => {
                    void onUpdateOptions({ ...options, strength });
                  }}
                />
              </div>

              <ToggleSwitch
                id="onboard-en-ng"
                label="Nigerian English pack (en-NG)"
                description="Keeps local words like abeg, wahala, and Lagos names intact."
                checked={options.enableEnNg}
                onChange={(enableEnNg) => {
                  void onUpdateOptions({ ...options, enableEnNg });
                }}
              />

              <ToggleSwitch
                id="onboard-pcm"
                label="Nigerian Pidgin pack (pcm)"
                description="Protects everyday Pidgin expressions such as wetin, dey, and abi."
                checked={options.enablePcm}
                onChange={(enablePcm) => {
                  void onUpdateOptions({ ...options, enablePcm });
                }}
              />

              {startupState.supported && (
                <ToggleSwitch
                  id="onboard-startup"
                  label="Start Ligature with Windows"
                  description="Starts silently in the system tray when you sign in so typing assistance is always ready."
                  checked={startupState.enabled}
                  onChange={(next) => {
                    void onToggleStartup(next);
                  }}
                />
              )}

              <div className="setting-row">
                <div className="setting-meta">
                  <span className="label">Global pause hotkey</span>
                  <span className="caption">
                    Works even if a foreground app stalls.
                  </span>
                </div>
                <span className="tag mono">{options.hotkey}</span>
              </div>
            </section>

            <div className="btn-row" style={{ justifyContent: "space-between" }}>
              <button
                type="button"
                className="btn"
                onClick={() => setStep("consent")}
              >
                Back
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={onFinishTour}
              >
                Open Settings
              </button>
            </div>
          </div>
        )}
      </div>
    </main>
  );
}
