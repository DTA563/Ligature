import { useEffect, useRef, useState } from "react";

interface PillProps {
  candidate: string;
  visible: boolean;
  announcePolite?: boolean;
  idleTimeoutMs?: number;
  listenWindowKeys?: boolean;
  onAccept: () => void;
  onDismiss: () => void;
}

export function Pill({
  candidate,
  visible,
  announcePolite = false,
  idleTimeoutMs = 2000,
  listenWindowKeys = true,
  onAccept,
  onDismiss,
}: PillProps) {
  const [accepting, setAccepting] = useState(false);
  const acceptTimerRef = useRef<number | null>(null);

  const triggerAccept = () => {
    if (!visible || accepting) return;
    setAccepting(true);
    if (acceptTimerRef.current !== null) {
      window.clearTimeout(acceptTimerRef.current);
    }
    acceptTimerRef.current = window.setTimeout(() => {
      setAccepting(false);
      onAccept();
    }, 180);
  };

  useEffect(() => {
    return () => {
      if (acceptTimerRef.current !== null) {
        window.clearTimeout(acceptTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (!visible) {
      setAccepting(false);
      return;
    }

    const idleTimer = window.setTimeout(() => {
      onDismiss();
    }, idleTimeoutMs);

    return () => {
      window.clearTimeout(idleTimer);
    };
  }, [visible, candidate, idleTimeoutMs, onDismiss]);

  useEffect(() => {
    if (!visible || !listenWindowKeys) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab") {
        event.preventDefault();
        triggerAccept();
      } else if (event.key === "Escape") {
        event.preventDefault();
        onDismiss();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  });

  if (!visible) return null;

  return (
    <div
      className={`pill ${accepting ? "is-accepting" : ""}`}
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
        onClick={onDismiss}
      >
        Esc
      </button>
    </div>
  );
}

export function StandalonePillView() {
  const params = new URLSearchParams(window.location.search);
  const initialCandidate = params.get("candidate") ?? "the";
  const suggestMode = params.get("suggest") !== "0";
  const [visible, setVisible] = useState(true);
  const [accepted, setAccepted] = useState(false);

  return (
    <div className="pill-standalone-wrap">
      {visible ? (
        <Pill
          candidate={initialCandidate}
          visible={visible}
          announcePolite={suggestMode}
          onAccept={() => {
            setAccepted(true);
            setVisible(false);
          }}
          onDismiss={() => setVisible(false)}
        />
      ) : (
        <span className="caption">
          {accepted ? `Accepted "${initialCandidate}"` : "Dismissed"}
        </span>
      )}
    </div>
  );
}
