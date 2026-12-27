import { useState, type FormEvent } from "react";
import { ToggleSwitch } from "../components/Controls";
import { SHORTHAND_PACK, STARTER_SNIPPETS } from "../data/shorthandPack";
import type { EngineOptionsDto, SnippetDto, UserWordDto } from "../ipc/types";

interface DictionaryScreenProps {
  words: UserWordDto[];
  snippets: SnippetDto[];
  options: EngineOptionsDto;
  onAddWord: (word: string) => Promise<void>;
  onRemoveWord: (word: string) => Promise<void>;
  onUpsertSnippet: (snippet: SnippetDto) => Promise<void>;
  onRemoveSnippet: (trigger: string) => Promise<void>;
  onUpsertSnippetsBatch: (snippets: SnippetDto[]) => Promise<number>;
  onRemoveSnippetsBatch: (triggers: string[]) => Promise<number>;
  onUpdateOptions: (next: EngineOptionsDto) => Promise<void>;
}

const SHORTHAND_TRIGGER_SET = new Set(
  SHORTHAND_PACK.map((item) => item.trigger.toLowerCase()),
);

function previewSnippetPlainText(body: string, allowVars: boolean): string {
  if (!allowVars) return body;
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  const iso = `${y}-${m}-${d}`;
  const day = now.toLocaleDateString("en-US", { weekday: "long" });
  return body
    .replaceAll("{date}", iso)
    .replaceAll("{isodate}", iso)
    .replaceAll("{time}", `${hh}:${mm}`)
    .replaceAll("{day}", day)
    .replaceAll("{year}", String(y))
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
  onUpsertSnippetsBatch,
  onRemoveSnippetsBatch,
  onUpdateOptions,
}: DictionaryScreenProps) {
  const [wordInput, setWordInput] = useState("");
  const [trigger, setTrigger] = useState("");
  const [body, setBody] = useState("");
  const [allowVars, setAllowVars] = useState(false);
  const [snippetFilter, setSnippetFilter] = useState("");
  const [starterNotice, setStarterNotice] = useState<string | null>(null);

  const hasAnyShorthand = snippets.some((s) =>
    SHORTHAND_TRIGGER_SET.has(s.trigger.toLowerCase()),
  );

  const handleAddStarterSnippets = async () => {
    const existing = new Set(snippets.map((s) => s.trigger.toLowerCase()));
    const toAdd = STARTER_SNIPPETS.filter(
      (item) => !existing.has(item.trigger.toLowerCase()),
    );
    if (toAdd.length === 0) {
      setStarterNotice("All starter snippets are already saved.");
      return;
    }
    const added = await onUpsertSnippetsBatch(toAdd);
    setStarterNotice(
      `Added ${added} starter snippet${added === 1 ? "" : "s"}.`,
    );
  };

  const handleAddShorthandPack = async () => {
    const existing = new Set(snippets.map((s) => s.trigger.toLowerCase()));
    const toAdd = SHORTHAND_PACK.filter(
      (item) => !existing.has(item.trigger.toLowerCase()),
    );
    if (toAdd.length === 0) {
      setStarterNotice("All 70 shorthand expansions are already saved.");
      return;
    }
    const added = await onUpsertSnippetsBatch(toAdd);
    setStarterNotice(
      `Added ${added} shorthand expansion${added === 1 ? "" : "s"}.`,
    );
  };

  const handleRemoveShorthandPack = async () => {
    const triggers = SHORTHAND_PACK.map((item) => item.trigger);
    const removed = await onRemoveSnippetsBatch(triggers);
    setStarterNotice(
      removed > 0
        ? `Removed ${removed} shorthand expansion${removed === 1 ? "" : "s"}.`
        : "No shorthand expansions were present.",
    );
  };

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

  const trimmedFilter = snippetFilter.trim().toLowerCase();
  const visibleSnippets = trimmedFilter
    ? snippets.filter(
        (s) =>
          s.trigger.toLowerCase().includes(trimmedFilter) ||
          s.body.toLowerCase().includes(trimmedFilter),
      )
    : snippets;

  return (
    <section aria-labelledby="dictionary-heading">
      <header className="page-header">
        <div>
          <h1 id="dictionary-heading" className="heading">
            Dictionary &amp; Snippets
          </h1>
          <p className="subtitle">
            Personal vocabulary, British/Commonwealth, Nigerian English &amp; Pidgin
            packs, diacritics, and plain-text snippets.
          </p>
        </div>
      </header>

      <div className="card">
        <h2 className="card-title">Language packs &amp; diacritics</h2>
        <ToggleSwitch
          id="dict-en-gb"
          label="British / Commonwealth English (en-GB)"
          description="Preserves colour, behaviour, organise, centre, programme, and 240+ Commonwealth spellings."
          checked={options.enableEnGb}
          onChange={(enableEnGb) => {
            void onUpdateOptions({ ...options, enableEnGb });
          }}
        />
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
          <span className="mono">{"{isodate}"}</span>,{" "}
          <span className="mono">{"{time}"}</span>,{" "}
          <span className="mono">{"{day}"}</span>,{" "}
          <span className="mono">{"{year}"}</span>,{" "}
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
            <button
              type="button"
              className="btn"
              onClick={() => {
                void handleAddStarterSnippets();
              }}
            >
              Add starter snippets
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                void handleAddShorthandPack();
              }}
            >
              Add shorthand pack (70)
            </button>
            {hasAnyShorthand && (
              <button
                type="button"
                className="btn"
                onClick={() => {
                  void handleRemoveShorthandPack();
                }}
              >
                Remove shorthand pack
              </button>
            )}
          </div>
          {starterNotice && (
            <p className="caption" role="status" style={{ marginTop: "0.55rem" }}>
              {starterNotice}
            </p>
          )}
        </form>

        {snippets.length > 8 && (
          <div className="field-group" style={{ marginTop: "1rem", marginBottom: "0.25rem" }}>
            <label htmlFor="snippet-filter" className="label">
              Filter snippets ({snippets.length})
            </label>
            <input
              id="snippet-filter"
              type="search"
              className="input"
              placeholder="Filter snippets…"
              value={snippetFilter}
              onChange={(e) => setSnippetFilter(e.target.value)}
            />
          </div>
        )}

        {visibleSnippets.length > 0 && (
          <ul className="item-list" aria-label="Saved snippets">
            {visibleSnippets.map((snippet) => (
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
