export function ContrastView() {
  const renderPillPair = (backdropLabel: string) => (
    <div className="contrast-pill-stack">
      <div className="pill-scope-light">
        <div
          className="pill"
          role="region"
          aria-label={`Light Pill over ${backdropLabel}`}
        >
          <span className="pill-word">the</span>
          <span className="pill-key">Tab</span>
          <span className="pill-action">Esc</span>
        </div>
      </div>
      <div className="pill-scope-dark">
        <div
          className="pill"
          role="region"
          aria-label={`Dark Pill over ${backdropLabel}`}
        >
          <span className="pill-word">receive</span>
          <span className="pill-key">Tab</span>
          <span className="pill-action">Esc</span>
        </div>
      </div>
    </div>
  );

  return (
    <main className="contrast-page">
      <header>
        <h1 className="heading">Pill &amp; Glass Contrast Matrix</h1>
        <p className="subtitle">
          Verifying Light Pill (<span className="mono">rgba(255,252,246,0.86)</span>) and
          Dark Pill (<span className="mono">rgba(28,25,21,0.86)</span>) at &ge;13px,
          weight &ge;500, and WCAG AA &ge;4.5:1 across extreme backdrops.
        </p>
      </header>

      <section className="contrast-grid" aria-label="Pill backdrop comparisons">
        <div className="contrast-tile contrast-tile-white" data-testid="backdrop-white">
          <span className="contrast-tile-label">Pure White (#FFFFFF)</span>
          {renderPillPair("white")}
        </div>

        <div className="contrast-tile contrast-tile-black" data-testid="backdrop-black">
          <span className="contrast-tile-label">Pure Black (#000000)</span>
          {renderPillPair("black")}
        </div>

        <div className="contrast-tile contrast-tile-noisy" data-testid="backdrop-noisy">
          <svg
            className="contrast-noise-svg"
            aria-hidden="true"
          >
            <defs>
              <pattern
                id="hf-noise-pattern"
                width="16"
                height="16"
                patternUnits="userSpaceOnUse"
              >
                <rect width="8" height="8" fill="#1b1a17" />
                <rect x="8" width="8" height="8" fill="#fffcf6" />
                <rect y="8" width="8" height="8" fill="#c8452c" />
                <rect x="8" y="8" width="8" height="8" fill="#2f3a8f" />
              </pattern>
            </defs>
            <rect width="100%" height="100%" fill="url(#hf-noise-pattern)" />
          </svg>
          <span className="contrast-tile-label">High-Frequency Noisy Backdrop</span>
          {renderPillPair("noisy")}
        </div>
      </section>
    </main>
  );
}
