import { useEffect, useRef, useState, type ChangeEvent, type KeyboardEvent } from "react";
import { ipcClient } from "../ipc/client";
import type { TestFieldResult } from "../ipc/types";
import { SegmentedControl } from "./Controls";
import { Pill } from "./Pill";

interface TestFieldBoxProps {
  suggestOnlyGlobal: boolean;
  enabled?: boolean;
  onAfterChange?: (bufferedChars: number) => void;
}

export function TestFieldBox({
  suggestOnlyGlobal,
  enabled = true,
  onAfterChange,
}: TestFieldBoxProps) {
  const [text, setText] = useState("");
  const [bufferedChars, setBufferedChars] = useState(0);
  const [previewMode, setPreviewMode] = useState<"autocorrect" | "suggestOnly">(
    suggestOnlyGlobal ? "suggestOnly" : "autocorrect",
  );
  const [lastAppliedFix, setLastAppliedFix] =
    useState<TestFieldResult["appliedFix"]>(null);
  const [suggestion, setSuggestion] =
    useState<TestFieldResult["suggestion"]>(null);
  const [undoNotice, setUndoNotice] = useState<string | null>(null);
  const [justFixed, setJustFixed] = useState(false);

  const justPressedBackspaceRef = useRef(false);
  const textRef = useRef(text);
  const lastFixRef = useRef(lastAppliedFix);
  const suggestionRef = useRef(suggestion);
  const flashTimerRef = useRef<number | null>(null);

  textRef.current = text;
  lastFixRef.current = lastAppliedFix;
  suggestionRef.current = suggestion;

  useEffect(() => {
    return () => {
      if (flashTimerRef.current !== null) {
        window.clearTimeout(flashTimerRef.current);
      }
    };
  }, []);

  const triggerFixFlash = () => {
    if (flashTimerRef.current !== null) {
      window.clearTimeout(flashTimerRef.current);
    }
    setJustFixed(true);
    flashTimerRef.current = window.setTimeout(() => {
      flashTimerRef.current = null;
      setJustFixed(false);
    }, 220);
  };

  const activeSuggestMode =
    suggestOnlyGlobal || previewMode === "suggestOnly";

  const handleChange = async (event: ChangeEvent<HTMLTextAreaElement>) => {
    const nextRaw = event.target.value;
    const prevSnapshot = textRef.current;
    const fixSnapshot = lastFixRef.current;
    const keyPressed = justPressedBackspaceRef.current
      ? "Backspace"
      : undefined;
    justPressedBackspaceRef.current = false;

    try {
      const result = await ipcClient.evalTestField({
        previousText: prevSnapshot,
        nextText: nextRaw,
        keyPressed,
        suggestOnlyOverride: activeSuggestMode,
        lastAppliedFix: fixSnapshot,
      });

      textRef.current = result.text;
      lastFixRef.current = result.appliedFix;
      suggestionRef.current = result.suggestion;

      setText(result.text);
      setBufferedChars(result.bufferedChars);
      setLastAppliedFix(result.appliedFix);
      setSuggestion(result.suggestion);
      if (result.appliedFix) {
        triggerFixFlash();
      }
      if (result.undoNotice) {
        setUndoNotice(result.undoNotice);
      } else if (result.appliedFix) {
        setUndoNotice(null);
      }
      onAfterChange?.(result.bufferedChars);
    } catch {
      textRef.current = nextRaw;
      setText(nextRaw);
    }
  };

  const acceptPill = async (chosenCandidate?: string) => {
    const activeSuggestion = suggestionRef.current;
    if (!activeSuggestion) return;
    const payload = chosenCandidate
      ? { ...activeSuggestion, candidate: chosenCandidate }
      : activeSuggestion;
    try {
      const accepted = await ipcClient.acceptTestFieldSuggestion(
        textRef.current,
        payload,
      );
      const appliedFix = payload.original
        ? {
            original: payload.original,
            replacement: payload.candidate,
            appId: "ligature-sandbox",
            startOffset: payload.startOffset,
            endOffset:
              payload.startOffset + payload.candidate.length,
          }
        : null;
      textRef.current = accepted.text;
      lastFixRef.current = appliedFix;
      suggestionRef.current = null;

      setText(accepted.text);
      setLastAppliedFix(appliedFix);
      setSuggestion(null);
      triggerFixFlash();
      onAfterChange?.(0);
    } catch {
      setSuggestion(null);
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Backspace") {
      justPressedBackspaceRef.current = true;
      return;
    }
    justPressedBackspaceRef.current = false;

    if (suggestionRef.current) {
      if (event.key === "Tab") {
        event.preventDefault();
        void acceptPill();
      } else if (event.key === "Escape") {
        event.preventDefault();
        setSuggestion(null);
      } else if (
        event.ctrlKey &&
        !event.altKey &&
        !event.metaKey &&
        !event.shiftKey &&
        (event.key === "2" || event.key === "3")
      ) {
        const idx = event.key === "2" ? 0 : 1;
        const alt = suggestionRef.current.alternatives?.[idx];
        if (alt) {
          event.preventDefault();
          void acceptPill(alt);
        }
      }
    }
  };

  return (
    <div
      className="card test-field-box"
      data-just-fixed={justFixed ? "true" : undefined}
      aria-labelledby="test-field-heading"
    >
      <div
        style={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          gap: "0.75rem",
          marginBottom: "0.5rem",
        }}
      >
        <h2 id="test-field-heading" className="card-title" style={{ margin: 0 }}>
          Test field
        </h2>
        <SegmentedControl
          label="Test field preview mode"
          value={activeSuggestMode ? "suggestOnly" : "autocorrect"}
          options={[
            { value: "autocorrect", label: "Autocorrect" },
            { value: "suggestOnly", label: "Suggest-only" },
          ]}
          onChange={(next) => {
            setPreviewMode(next);
            setSuggestion(null);
          }}
        />
      </div>

      {!enabled && (
        <div className="notice-banner" role="status" style={{ marginBottom: "0.65rem" }}>
          <span>Typing assistance is currently paused. Resume above to test live fixes here.</span>
        </div>
      )}

      <label htmlFor="test-field-input" className="caption" style={{ display: "block", marginBottom: "0.6rem" }}>
        Try typing <span className="mono">honestly </span>,{" "}
        <span className="mono">don;t </span>,{" "}
        <span className="mono">teh </span>,{" "}
        <span className="mono">abeg </span>, or{" "}
        <span className="mono">disapp</span> +{" "}
        <span className="mono">Tab</span>. Press{" "}
        <span className="mono">Backspace</span> right after a fix to undo and teach Ligature.
      </label>

      <textarea
        id="test-field-input"
        className="textarea"
        rows={3}
        value={text}
        onChange={handleChange}
        onKeyDown={handleKeyDown}
        placeholder="Type here to test offline fixes and the Paper & Ink Pill..."
      />

      <div
        style={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          gap: "0.75rem",
          marginTop: "0.75rem",
        }}
      >
        <span className="caption" data-testid="test-field-buffer">
          Right now in memory: the last {bufferedChars} characters
        </span>

        {suggestion && (
          <Pill
            candidate={suggestion.candidate}
            alternatives={suggestion.alternatives}
            visible={Boolean(suggestion)}
            kind={suggestion.kind}
            announcePolite={activeSuggestMode}
            idleTimeoutMs={3500}
            listenWindowKeys={false}
            onAccept={(chosen) => {
              void acceptPill(chosen);
            }}
            onDismiss={() => setSuggestion(null)}
          />
        )}
      </div>

      {undoNotice && (
        <div
          className="notice-banner info"
          role="status"
          style={{ marginTop: "0.75rem", marginBottom: 0 }}
        >
          <span>{undoNotice}</span>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => setUndoNotice(null)}
          >
            Dismiss
          </button>
        </div>
      )}
    </div>
  );
}
