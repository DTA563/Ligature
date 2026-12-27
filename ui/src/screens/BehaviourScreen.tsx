import { SegmentedControl, ToggleSwitch } from "../components/Controls";
import type {
  EngineOptionsDto,
  StartupStateDto,
  Strength,
  ThemeMode,
} from "../ipc/types";

interface BehaviourScreenProps {
  options: EngineOptionsDto;
  startupState: StartupStateDto;
  onUpdateOptions: (next: EngineOptionsDto) => Promise<void>;
  onToggleStartup: (enabled: boolean) => Promise<void>;
}

export function BehaviourScreen({
  options,
  startupState,
  onUpdateOptions,
  onToggleStartup,
}: BehaviourScreenProps) {
  return (
    <section aria-labelledby="behaviour-heading">
      <header className="page-header">
        <div>
          <h1 id="behaviour-heading" className="heading">
            Behaviour &amp; Appearance
          </h1>
          <p className="subtitle">
            Tune correction strength, typing habits, Paper &amp; Ink theme, and reading comfort.
          </p>
        </div>
      </header>

      <div className="card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="label">Correction strength</span>
            <span className="caption">
              Gentle = high-confidence typos only; Eager = broader edit-distance fixes.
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
          id="beh-suggest-only"
          label="Global Suggest-only mode"
          description="Never rewrite text automatically — show the floating Pill and accept with Tab."
          checked={options.suggestOnlyGlobal}
          onChange={(suggestOnlyGlobal) => {
            void onUpdateOptions({ ...options, suggestOnlyGlobal });
          }}
        />

        <ToggleSwitch
          id="beh-word-suggestions"
          label="Live word suggestions"
          description="Offer offline word completions and next-word predictions in the Pill (press Tab to accept)."
          checked={options.wordSuggestions}
          onChange={(wordSuggestions) => {
            void onUpdateOptions({ ...options, wordSuggestions });
          }}
        />

        <ToggleSwitch
          id="beh-capslock"
          label="CapsLock-accident fix"
          description="Fixes words like tODAY → Today when Shift and CapsLock collide."
          checked={options.capslockFix}
          onChange={(capslockFix) => {
            void onUpdateOptions({ ...options, capslockFix });
          }}
        />

        <ToggleSwitch
          id="beh-sentence-caps"
          label="Sentence capitalisation"
          description="Capitalises the first letter after sentence-ending punctuation."
          checked={options.sentenceCapitalisation}
          onChange={(sentenceCapitalisation) => {
            void onUpdateOptions({ ...options, sentenceCapitalisation });
          }}
        />

        <ToggleSwitch
          id="beh-double-space"
          label="Double-space inserts period"
          description="Turns two trailing spaces after a word into a period and a space."
          checked={options.doubleSpacePeriod}
          onChange={(doubleSpacePeriod) => {
            void onUpdateOptions({ ...options, doubleSpacePeriod });
          }}
        />

        <ToggleSwitch
          id="beh-smart-punctuation"
          label="Smart punctuation spacing"
          description="Removes accidental spaces before commas, periods, and question/exclamation marks (hello , → hello,)."
          checked={options.smartPunctuation}
          onChange={(smartPunctuation) => {
            void onUpdateOptions({ ...options, smartPunctuation });
          }}
        />

        <ToggleSwitch
          id="beh-double-word"
          label="Fix accidental repeated words"
          description="Collapses accidental repeats like 'the the ' → 'the ' and 'and and ' → 'and '."
          checked={options.doubleWordFix}
          onChange={(doubleWordFix) => {
            void onUpdateOptions({ ...options, doubleWordFix });
          }}
        />

        <ToggleSwitch
          id="beh-typographic"
          label="Typographic symbols (-- → —, -> → →, ... → …)"
          description="Turns exact prose tokens --, ->, <-, <->, =>, and ... into crisp Unicode symbols."
          checked={options.typographicSymbols}
          onChange={(typographicSymbols) => {
            void onUpdateOptions({ ...options, typographicSymbols });
          }}
        />
      </div>

      <div className="card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="label">Theme</span>
            <span className="caption">
              Paper &amp; Ink light, warm dark ink, or follow your Windows setting.
            </span>
          </div>
          <SegmentedControl<ThemeMode>
            label="Theme mode"
            value={options.theme}
            options={[
              { value: "system", label: "System" },
              { value: "light", label: "Light" },
              { value: "dark", label: "Dark" },
            ]}
            onChange={(theme) => {
              void onUpdateOptions({ ...options, theme });
            }}
          />
        </div>

        <ToggleSwitch
          id="beh-dyslexia"
          label="Dyslexia-friendly typography"
          description="Switches to OpenDyslexic fallback with wider letter and line spacing."
          checked={options.dyslexiaFont}
          onChange={(dyslexiaFont) => {
            void onUpdateOptions({ ...options, dyslexiaFont });
          }}
        />

        {startupState.supported && (
          <>
            <ToggleSwitch
              id="beh-startup"
              label="Start Ligature with Windows"
              description="Starts silently in the system tray when you sign in so typing assistance is always ready."
              checked={startupState.enabled}
              onChange={(next) => {
                void onToggleStartup(next);
              }}
            />
            {startupState.disabledByUserOrPolicy && (
              <p className="caption" style={{ marginTop: "0.35rem" }}>
                Startup is currently disabled in Windows Settings → Apps → Startup.
              </p>
            )}
          </>
        )}

        <div className="setting-row">
          <div className="setting-meta">
            <span className="label">Global pause hotkey</span>
            <span className="caption">
              Registered directly with Windows so it responds even under load.
            </span>
          </div>
          <span className="tag mono">{options.hotkey}</span>
        </div>
      </div>
    </section>
  );
}
