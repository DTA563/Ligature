import { useState, type FormEvent } from "react";
import { ToggleSwitch } from "../components/Controls";
import type { EngineOptionsDto, SnippetDto, UserWordDto } from "../ipc/types";

interface DictionaryScreenProps {
  words: UserWordDto[];
  snippets: SnippetDto[];
  options: EngineOptionsDto;
  onAddWord: (word: string) => Promise<void>;
  onRemoveWord: (word: string) => Promise<void>;
  onUpsertSnippet: (snippet: SnippetDto) => Promise<void>;
  onRemoveSnippet: (trigger: string) => Promise<void>;
  onUpdateOptions: (next: EngineOptionsDto) => Promise<void>;
}

function previewSnippetPlainText(body: string, allowVars: boolean): string {
  if (!allowVars) return body;
  return body
    .replaceAll("{date}", "2026-12-02")
    .replaceAll("{time}", "09:30")
    .replaceAll("{clipboard}", "clipboard-text");
}

export function DictionaryScreen({
  words,
  snippets,
  options,
  onAddWord,
  onRemoveWord,
  onUpsertSnippet,
  onRemoveSnippet,
  onUpdateOptions,
}: DictionaryScreenProps) {
  const [wordInput, setWordInput] = useState("");
  const [trigger, setTrigger] = useState("");
  const [body, setBody] = useState("");
  const [allowVars, setAllowVars] = useState(false);

  const handleAddWord = async (event: FormEvent) => {
    event.preventDefault();
    const cleaned = wordInput.trim();
    if (!cleaned) return;
    await onAddWord(cleaned);
    setWordInput("");
  };

  const handleSaveSnippet = async (event: FormEvent) => {
    event.preventDefault();
    const cleanedTrigger = trigger.trim();
    if (!cleanedTrigger || !body.trim()) return;
    await onUpsertSnippet({
      trigger: cleanedTrigger,
      body,
      allowVars,
    });
    setTrigger("");
    setBody("");
    setAllowVars(false);
  };

  return (
    <section aria-labelledby="dictionary-heading">
      <header className="page-header">
        <div>
          <h1 id="dictionary-heading" className="heading">
            Dictionary &amp; Snippets
          </h1>
          <p className="subtitle">
            Personal vocabulary, Nigerian English &amp; Pidgin packs, diacritics, and
            plain-text snippets.
          </p>
        </div>
      </header>

      <div className="card">
        <h2 className="card-title">Language packs &amp; diacritics</h2>
        <ToggleSwitch
          id="dict-en-ng"
          label="Nigerian English pack (en-NG)"
          description="Recognizes local words, foods, places, and names without mangling them."
          checked={options.enableEnNg}
          onChange={(enableEnNg) => {
            void onUpdateOptions({ ...options, enableEnNg });
          }}
        />
        <ToggleSwitch
          id="dict-pcm"
          label="Nigerian Pidgin pack (pcm)"
          description="Keeps Pidgin expressions (abeg, wahala, wetin, dey, abi) untouched."
          checked={options.enablePcm}
          onChange={(enablePcm) => {
            void onUpdateOptions({ ...options, enablePcm });
          }}
        />
        <ToggleSwitch
          id="dict-diacritics"
          label="Yoruba / Igbo dot-below diacritics helper"
          description="Turns o. → ọ, s. → ṣ, e. → ẹ, i. → ị, u. → ụ, n. → ṅ at word boundaries."
          checked={options.diacriticsHelper}
          onChange={(diacriticsHelper) => {
            void onUpdateOptions({ ...options, diacriticsHelper });
          }}
        />
      </div>

      <div className="card">
        <h2 className="card-title">Personal dictionary</h2>
        <form className="inline-form" onSubmit={(e) => void handleAddWord(e)}>
          <div className="field-group">
            <label htmlFor="personal-word-input" className="label">
              Add personal word
            </label>
            <input
              id="personal-word-input"
              type="text"
              className="input mono"
              placeholder="e.g. Adebayo"
              value={wordInput}
              onChange={(e) => setWordInput(e.target.value)}
            />
          </div>
          <button type="submit" className="btn btn-primary">
            Add word
          </button>
        </form>

        {words.length > 0 ? (
          <ul className="chip-list" aria-label="Personal words">
            {words.map((entry) => (
              <li key={entry.word} className="word-chip">
                <span>{entry.word}</span>
                <span className="tag">
                  {entry.kind === "localPack" ? "Local" : "Personal"}
                </span>
                <button
                  type="button"
                  className="chip-remove"
                  aria-label={`Remove word ${entry.word}`}
                  onClick={() => {
                    void onRemoveWord(entry.word);
                  }}
                >
                  ×
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="caption" style={{ marginTop: "0.75rem" }}>
            No personal words saved yet.
          </p>
        )}
      </div>

      <div className="card">
        <h2 className="card-title">Plain-text snippets</h2>
        <p className="caption" style={{ marginBottom: "0.85rem" }}>
          Expands plain text on word boundaries. Optional variables:{" "}
          <span className="mono">{"{date}"}</span>,{" "}
          <span className="mono">{"{time}"}</span>,{" "}
          <span className="mono">{"{clipboard}"}</span> (never expands clipboard in
          password fields).
        </p>

        <form onSubmit={(e) => void handleSaveSnippet(e)}>
          <div className="field-group">
            <label htmlFor="snippet-trigger" className="label">
              Trigger
            </label>
            <input
              id="snippet-trigger"
              type="text"
              className="input mono"
              placeholder="e.g. addr"
              value={trigger}
              onChange={(e) => setTrigger(e.target.value)}
            />
          </div>

          <div className="field-group">
            <label htmlFor="snippet-body" className="label">
              Expansion text
            </label>
            <textarea
              id="snippet-body"
              className="textarea"
              rows={2}
              placeholder="Plain text replacement..."
              value={body}
              onChange={(e) => setBody(e.target.value)}
            />
          </div>

          <ToggleSwitch
            id="snippet-allow-vars"
            label="Allow {date}, {time}, {clipboard} variables"
            checked={allowVars}
            onChange={setAllowVars}
          />

          {body.trim() && (
            <div className="card-subtle" style={{ margin: "0.75rem 0" }}>
              <span className="caption" style={{ display: "block", marginBottom: "0.2rem" }}>
                Safe plain-text preview
              </span>
              <span className="mono" data-testid="snippet-live-preview">
                {previewSnippetPlainText(body, allowVars)}
              </span>
            </div>
          )}

          <div className="btn-row" style={{ marginTop: "0.75rem" }}>
            <button type="submit" className="btn btn-primary">
              Save snippet
            </button>
          </div>
        </form>

        {snippets.length > 0 && (
          <ul className="item-list" aria-label="Saved snippets">
            {snippets.map((snippet) => (
              <li key={snippet.trigger} className="item-row">
                <div className="item-row-content">
                  <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "0.5rem" }}>
                    <span className="mono" style={{ fontWeight: 700 }}>
                      {snippet.trigger}
                    </span>
                    <span aria-hidden="true">→</span>
                    <span className="snippet-row-body">{snippet.body}</span>
                    {snippet.allowVars && <span className="tag">Vars</span>}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn btn-sm"
                  aria-label={`Remove snippet ${snippet.trigger}`}
                  onClick={() => {
                    void onRemoveSnippet(snippet.trigger);
                  }}
                >
                  Remove
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
