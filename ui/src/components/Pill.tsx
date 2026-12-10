import { useCallback, useEffect, useRef, useState } from "react";

export type PillPlacement = "below" | "above";

interface PillProps {
  candidate: string;
  visible: boolean;
  placement?: PillPlacement;
  announcePolite?: boolean;
  idleTimeoutMs?: number;
  listenWindowKeys?: boolean;
  onAccept: () => void;
  onDismiss: () => void;
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function Pill({
  candidate,
  visible,
  placement = "below",
  announcePolite = false,
  idleTimeoutMs = 2000,
  listenWindowKeys = true,
  onAccept,
  onDismiss,
}: PillProps) {
  const [accepting, setAccepting] = useState(false);
  const [exiting, setExiting] = useState(false);
  const acceptTimerRef = useRef<number | null>(null);
  const exitTimerRef = useRef<number | null>(null);
  const busyRef = useRef(false);
  const onAcceptRef = useRef(onAccept);
  const onDismissRef = useRef(onDismiss);

  onAcceptRef.current = onAccept;
  onDismissRef.current = onDismiss;

  const clearPendingTimers = useCallback(() => {
    if (acceptTimerRef.current !== null) {
      window.clearTimeout(acceptTimerRef.current);
      acceptTimerRef.current = null;
    }
    if (exitTimerRef.current !== null) {
      window.clearTimeout(exitTimerRef.current);
      exitTimerRef.current = null;
    }
    busyRef.current = false;
  }, []);

  const triggerDismiss = useCallback(
    (animateExit: boolean) => {
      if (!visible || busyRef.current) return;
      clearPendingTimers();
      if (!animateExit || prefersReducedMotion()) {
        setExiting(false);
        onDismissRef.current();
        return;
      }
      busyRef.current = true;
      setExiting(true);
      exitTimerRef.current = window.setTimeout(() => {
        exitTimerRef.current = null;
        busyRef.current = false;
        setExiting(false);
        onDismissRef.current();
      }, 100);
    },
    [visible, clearPendingTimers],
  );

  const triggerAccept = useCallback(() => {
    if (!visible || busyRef.current) return;
    clearPendingTimers();
    if (prefersReducedMotion()) {
      setAccepting(false);
      onAcceptRef.current();
      return;
    }
    busyRef.current = true;
    setAccepting(true);
    acceptTimerRef.current = window.setTimeout(() => {
      acceptTimerRef.current = null;
      busyRef.current = false;
      setAccepting(false);
      onAcceptRef.current();
    }, 180);
  }, [visible, clearPendingTimers]);

  useEffect(() => {
    return () => {
      clearPendingTimers();
    };
  }, [clearPendingTimers]);

  useEffect(() => {
    clearPendingTimers();
    setAccepting(false);
    setExiting(false);

    if (!visible) {
      return;
    }

    const idleTimer = window.setTimeout(() => {
      triggerDismiss(true);
    }, idleTimeoutMs);

    return () => {
      window.clearTimeout(idleTimer);
    };
  }, [visible, candidate, idleTimeoutMs, clearPendingTimers, triggerDismiss]);

  useEffect(() => {
    if (!visible || !listenWindowKeys) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab") {
        event.preventDefault();
        triggerAccept();
      } else if (event.key === "Escape") {
        event.preventDefault();
        triggerDismiss(false);
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [visible, listenWindowKeys, triggerAccept, triggerDismiss]);

  if (!visible) return null;

  return (
    <div
      className={`pill ${accepting ? "is-accepting" : ""} ${exiting ? "is-exiting" : ""}`}
      data-placement={placement}
      role={announcePolite ? "status" : "region"}
      aria-live={announcePolite ? "polite" : "off"}
      aria-label={`Suggestion: ${candidate}`}
    >
      <span className="pill-word">{candidate}</span>
      <span className="pill-key">Tab</span>
      <button
        type="button"
        className="pill-action"
        aria-label={`Accept suggestion ${candidate}`}
        onClick={triggerAccept}
      >
        Accept
      </button>
      <button
        type="button"
        className="pill-action"
        aria-label="Dismiss suggestion"
        onClick={() => triggerDismiss(false)}
      >
        Esc
      </button>
    </div>
  );
}

interface StandalonePillEventDetail {
  visible?: boolean;
  candidate?: string;
  placement?: PillPlacement;
  suggestMode?: boolean;
}

export function StandalonePillView() {
  const params = new URLSearchParams(window.location.search);
  const queryCandidate = params.get("candidate");
  const initialSuggestMode = params.get("suggest") !== "0";

  const [candidate, setCandidate] = useState(queryCandidate ?? "");
  const [visible, setVisible] = useState(Boolean(queryCandidate));
  const [placement, setPlacement] = useState<PillPlacement>("below");
  const [suggestMode, setSuggestMode] = useState(initialSuggestMode);

  useEffect(() => {
    const onPillEvent = (event: Event) => {
      const detail = (event as CustomEvent<StandalonePillEventDetail>).detail;
      if (!detail) return;
      if (detail.visible) {
        if (typeof detail.candidate === "string") {
          setCandidate(detail.candidate);
        }
        setPlacement(detail.placement === "above" ? "above" : "below");
        if (typeof detail.suggestMode === "boolean") {
          setSuggestMode(detail.suggestMode);
        }
        setVisible(true);
      } else {
        setVisible(false);
      }
    };

    window.addEventListener("ligature:pill", onPillEvent);
    return () => {
      window.removeEventListener("ligature:pill", onPillEvent);
    };
  }, []);

  if (!visible || !candidate) {
    return null;
  }

  return (
    <div className="pill-standalone-wrap">
      <Pill
        candidate={candidate}
        visible={visible}
        placement={placement}
        announcePolite={suggestMode}
        onAccept={() => setVisible(false)}
        onDismiss={() => setVisible(false)}
      />
    </div>
  );
}
