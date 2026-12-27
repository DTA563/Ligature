import { InkRibbon } from "../components/InkRibbon";

interface AboutScreenProps {
  dictionaryWords: number;
  onReplayOnboarding: () => void;
}

export function AboutScreen({
  dictionaryWords,
  onReplayOnboarding,
}: AboutScreenProps) {
  return (
    <section aria-labelledby="about-heading">
      <header className="page-header">
        <div>
          <div style={{ display: "flex", alignItems: "center", gap: "0.55rem" }}>
            <InkRibbon width={34} height={19} />
            <h1 id="about-heading" className="heading" style={{ margin: 0 }}>
              About Ligature
            </h1>
          </div>
          <p className="subtitle" style={{ marginTop: "0.25rem" }}>
            Ligature v0.1.1 &bull; Dual-licensed under MIT / Apache-2.0
          </p>
        </div>
        <span className="tag mono">v0.1.1</span>
      </header>

      <div className="card">
        <h2 className="card-title">What I&apos;m never allowed to do</h2>
        <ul style={{ margin: "0.5rem 0 0", paddingLeft: "1.2rem" }}>
          <li>Store typed keystrokes, active word buffers, or window titles to disk.</li>
          <li>Send network requests, crash telemetry, or dictionary updates in v1.</li>
          <li>Run inside password fields, password managers, terminals, IDEs, or elevated windows.</li>
          <li>Block or delay physical typing — if anything stalls, Ligature fails open immediately.</li>
        </ul>
      </div>

      <div className="card">
        <h2 className="card-title">Offline engine snapshot</h2>
        <p className="caption" style={{ marginBottom: "0.9rem" }}>
          Bundled lexicon &amp; active packs loaded locally: {dictionaryWords.toLocaleString()} words.
        </p>
        <button
          type="button"
          className="btn btn-primary"
          onClick={onReplayOnboarding}
        >
          Replay first-run tour
        </button>
      </div>
    </section>
  );
}
