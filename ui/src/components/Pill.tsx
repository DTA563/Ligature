import { useCallback, useEffect, useRef, useState } from "react";

export type PillPlacement = "below" | "above";
export type PillSuggestionKind = "correction" | "completion" | "nextWord";

interface PillProps {
  candidate: string;
  alternatives?: string[];
  visible: boolean;
  placement?: PillPlacement;
  kind?: PillSuggestionKind;
  announcePolite?: boolean;
  idleTimeoutMs?: number;
  listenWindowKeys?: boolean;
  onAccept: (chosenCandidate?: string) => void;
  onDismiss: () => void;
}

const KIND_BADGE_LABEL: Record<PillSuggestionKind, string> = {
  correction: "Fix",
  completion: "Complete",
  nextWord: "Next",
};

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function Pill({
  candidate,
  alternatives = [],
  visible,
  placement = "below",
  kind,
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

  const triggerAccept = useCallback(
    (override?: string) => {
      if (!visible || busyRef.current) return;
      clearPendingTimers();
      if (prefersReducedMotion()) {
        setAccepting(false);
        onAcceptRef.current(override);
        return;
      }
      busyRef.current = true;
      setAccepting(true);
      acceptTimerRef.current = window.setTimeout(() => {
        acceptTimerRef.current = null;
        busyRef.current = false;
        setAccepting(false);
        onAcceptRef.current(override);
      }, 180);
    },
    [visible, clearPendingTimers],
  );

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
      } else if (
        event.ctrlKey &&
        !event.altKey &&
        !event.metaKey &&
        !event.shiftKey &&
        (event.key === "2" || event.key === "3")
      ) {
        const idx = event.key === "2" ? 0 : 1;
        if (alternatives[idx]) {
          event.preventDefault();
          triggerAccept(alternatives[idx]);
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [visible, listenWindowKeys, alternatives, triggerAccept, triggerDismiss]);

  if (!visible) return null;

  const badgeText = kind ? KIND_BADGE_LABEL[kind] : null;
  const visibleAlts = alternatives.slice(0, 2);

  return (
    <div
      className={`pill ${accepting ? "is-accepting" : ""} ${exiting ? "is-exiting" : ""}`}
      data-placement={placement}
      data-kind={kind}
      role={announcePolite ? "status" : "region"}
      aria-live={announcePolite ? "polite" : "off"}
      aria-label={`Suggestion: ${candidate}`}
    >
      {badgeText && <span className="pill-badge">{badgeText}</span>}
      <span key={candidate} className="pill-word pill-word-swap">
        {candidate}
      </span>
      <span className="pill-key">Tab</span>
      {visibleAlts.map((alt, idx) => (
        <button
          key={`${alt}-${idx}`}
          type="button"
          className="pill-alt-chip"
          aria-label={`Accept alternative ${alt}`}
          onClick={() => triggerAccept(alt)}
        >
          <span className="pill-alt-word">{alt}</span>
          <span className="pill-key">Ctrl+{idx + 2}</span>
        </button>
      ))}
      <button
        type="button"
        className="pill-action"
        aria-label={`Accept suggestion ${candidate}`}
        onClick={() => triggerAccept()}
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
  alternatives?: string[];
  placement?: PillPlacement;
  suggestMode?: boolean;
  kind?: PillSuggestionKind;
}

export function StandalonePillView() {
  const params = new URLSearchParams(window.location.search);
  const queryCandidate = params.get("candidate");
  const initialSuggestMode = params.get("suggest") !== "0";

  const [candidate, setCandidate] = useState(queryCandidate ?? "");
  const [alternatives, setAlternatives] = useState<string[]>([]);
  const [visible, setVisible] = useState(Boolean(queryCandidate));
  const [placement, setPlacement] = useState<PillPlacement>("below");
  const [suggestMode, setSuggestMode] = useState(initialSuggestMode);
  const [kind, setKind] = useState<PillSuggestionKind | undefined>(undefined);

  useEffect(() => {
    const onPillEvent = (event: Event) => {
      const detail = (event as CustomEvent<StandalonePillEventDetail>).detail;
      if (!detail) return;
      if (detail.visible) {
        if (typeof detail.candidate === "string") {
          setCandidate(detail.candidate);
        }
        setAlternatives(
          Array.isArray(detail.alternatives)
            ? detail.alternatives.filter((a): a is string => typeof a === "string").slice(0, 2)
            : [],
        );
        setPlacement(detail.placement === "above" ? "above" : "below");
        if (typeof detail.suggestMode === "boolean") {
          setSuggestMode(detail.suggestMode);
        }
        if (
          detail.kind === "correction" ||
          detail.kind === "completion" ||
          detail.kind === "nextWord"
        ) {
          setKind(detail.kind);
        } else {
          setKind(undefined);
        }
        setVisible(true);
      } else {
        setVisible(false);
        setAlternatives([]);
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
        alternatives={alternatives}
        visible={visible}
        placement={placement}
        kind={kind}
        announcePolite={suggestMode}
        idleTimeoutMs={3500}
        onAccept={() => setVisible(false)}
        onDismiss={() => setVisible(false)}
      />
    </div>
  );
}
