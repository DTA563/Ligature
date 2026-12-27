import { useEffect, useRef, useState } from "react";

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/**
 * Installs a document visibility listener that sets `data-hidden="true"` on
 * `<html>` whenever the window is hidden in the tray, pausing CSS animations.
 */
export function installVisibilityPause(): void {
  if (typeof document === "undefined") return;
  const sync = () => {
    if (document.hidden) {
      document.documentElement.setAttribute("data-hidden", "true");
    } else {
      document.documentElement.removeAttribute("data-hidden");
    }
  };
  sync();
  document.addEventListener("visibilitychange", sync);
}

/**
 * Smoothly counts a displayed integer toward `target` using `requestAnimationFrame`.
 * Jumps immediately when `prefers-reduced-motion: reduce` is active or `document.hidden`.
 */
export function useCountUp(target: number, durationMs = 600): number {
  const [display, setDisplay] = useState(target);
  const currentRef = useRef(target);

  useEffect(() => {
    const startVal = currentRef.current;
    if (
      startVal === target ||
      typeof window === "undefined" ||
      prefersReducedMotion() ||
      document.hidden
    ) {
      currentRef.current = target;
      setDisplay(target);
      return;
    }

    let rafId = 0;
    const startTime = performance.now();
    const delta = target - startVal;

    const tick = (now: number) => {
      const elapsed = now - startTime;
      const t = Math.min(1, elapsed / durationMs);
      // Cubic ease-out matching --ease-ink
      const eased = 1 - Math.pow(1 - t, 3);
      const next = Math.round(startVal + delta * eased);
      currentRef.current = next;
      setDisplay(next);
      if (t < 1) {
        rafId = window.requestAnimationFrame(tick);
      } else {
        currentRef.current = target;
        setDisplay(target);
      }
    };

    rafId = window.requestAnimationFrame(tick);
    return () => {
      window.cancelAnimationFrame(rafId);
    };
  }, [target, durationMs]);

  return display;
}
