import { useState } from "react";

export function App() {
  const [sampleText, setSampleText] = useState("");

  const trimmed = sampleText.trimEnd();
  const lastWord = trimmed.split(/\s+/).pop() ?? "";
  const suggestion =
    lastWord === "teh" ? "the" : lastWord === "abeg" ? null : null;

  return (
    <main className="shell">
      <header>
        <span className="status-badge">Offline &bull; 0 characters stored</span>
        <h1 className="heading">Ligature</h1>
        <p className="subtitle">
          Type fast. It quietly fixes the small stuff. Nothing you type is
          stored or sent anywhere.
        </p>
      </header>

      <section className="card" aria-labelledby="test-field-heading">
        <h2 id="test-field-heading" className="label">
          Test field
        </h2>
        <label htmlFor="test-field-input" className="subtitle">
          Try typing locally inside the sandbox (e.g. &ldquo;teh&rdquo;):
        </label>
        <textarea
          id="test-field-input"
          className="test-input"
          rows={3}
          value={sampleText}
          onChange={(event) => setSampleText(event.target.value)}
          placeholder="Type here to preview the Paper & Ink Pill..."
        />

        {suggestion && (
          <div style={{ marginTop: "0.75rem" }}>
            <div className="pill" role="status" aria-live="polite">
              <span>{suggestion}</span>
              <span className="pill-key">Tab</span>
            </div>
          </div>
        )}
      </section>
    </main>
  );
}

export default App;
