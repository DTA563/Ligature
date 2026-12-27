interface InkRibbonProps {
  className?: string;
  width?: number;
  height?: number;
}

/**
 * Self-drawing calligraphy ligature stroke using GPU-light `stroke-dashoffset`.
 * Draws once on mount, respects `prefers-reduced-motion`, and pauses when hidden.
 */
export function InkRibbon({
  className = "",
  width = 36,
  height = 20,
}: InkRibbonProps) {
  return (
    <svg
      className={`ink-ribbon ${className}`.trim()}
      width={width}
      height={height}
      viewBox="0 0 72 40"
      fill="none"
      aria-hidden="true"
    >
      <path
        className="ink-ribbon-path"
        d="M6 31 C16 31, 20 8, 30 8 C39 8, 33 32, 43 32 C52 32, 54 11, 66 13"
        stroke="currentColor"
        strokeWidth="3.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <circle className="ink-ribbon-dot" cx="65.5" cy="13" r="2.2" fill="var(--vermilion)" />
    </svg>
  );
}
