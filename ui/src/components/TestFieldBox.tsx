import { useRef, useState, type ChangeEvent, type KeyboardEvent } from "react";
import { ipcClient } from "../ipc/client";
import type { TestFieldResult } from "../ipc/types";
import { SegmentedControl } from "./Controls";
import { Pill } from "./Pill";

interface TestFieldBoxProps {
  suggestOnlyGlobal: boolean;
  onAfterChange?: (bufferedChars: number) => void;
}

export function TestFieldBox({
  suggestOnlyGlobal,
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
  const justPressedBackspaceRef = useRef(false);

  const activeSuggestMode =
    suggestOnlyGlobal || previewMode === "suggestOnly";

  const handleChange = async (event: ChangeEvent<HTMLTextAreaElement>) => {
    const nextRaw = event.target.value;
    const keyPressed = justPressedBackspaceRef.current
      ? "Backspace"
      : undefined;
    justPressedBackspaceRef.current = false;

    const result = await ipcClient.evalTestField({
      previousText: text,
      nextText: nextRaw,
      keyPressed,
      suggestOnlyOverride: activeSuggestMode,
      lastAppliedFix,
    });

    setText(result.text);
    setBufferedChars(result.bufferedChars);
    setLastAppliedFix(result.appliedFix);
    setSuggestion(result.suggestion);
    if (result.undoNotice) {
      setUndoNotice(result.undoNotice);
    } else if (result.appliedFix) {
      setUndoNotice(null);
    }
    onAfterChange?.(result.bufferedChars);
  };

  const acceptPill = async () => {
    if (!suggestion) return;
    const accepted = await ipcClient.acceptTestFieldSuggestion(text, suggestion);
    setText(accepted.text);
    setLastAppliedFix({
      original: suggestion.original,
      replacement: suggestion.candidate,
      appId: "ligature-sandbox",
      startOffset: suggestion.startOffset,
      endOffset: suggestion.startOffset + suggestion.candidate.length,
    });
    setSuggestion(null);
    onAfterChange?.(0);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Backspace") {
      justPressedBackspaceRef.current = true;
      return;
    }
    justPressedBackspaceRef.current = false;

    if (suggestion) {
      if (event.key === "Tab") {
        event.preventDefault();
        void acceptPill();
      } else if (event.key === "Escape") {
        event.preventDefault();
        setSuggestion(null);
      }
    }
  };

  return (
    <div className="card" aria-labelledby="test-field-heading">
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

      <label htmlFor="test-field-input" className="caption" style={{ display: "block", marginBottom: "0.6rem" }}>
        Try typing <span className="mono">teh </span>,{" "}
        <span className="mono">dont </span>,{" "}
        <span className="mono">abeg </span>,{" "}
        <span className="mono">omw </span>, or{" "}
        <span className="mono">o. </span>. Press{" "}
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
            visible={Boolean(suggestion)}
            announcePolite={activeSuggestMode}
            listenWindowKeys={false}
            onAccept={() => {
              void acceptPill();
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
