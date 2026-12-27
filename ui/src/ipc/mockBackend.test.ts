import { beforeEach, describe, expect, it } from "vitest";
import { SHORTHAND_PACK } from "../data/shorthandPack";
import { mockBackend } from "./mockBackend";

describe("mockBackend offline typing & state", () => {
  beforeEach(() => {
    mockBackend.reset();
  });

  it("fixes common typos and contractions while leaving en-NG/pcm words untouched", () => {
    const teh = mockBackend.evalTestField({ previousText: "", nextText: "teh " });
    expect(teh.text).toBe("the ");
    expect(teh.bufferedChars).toBe(0);

    const iFix = mockBackend.evalTestField({
      previousText: "hello ",
      nextText: "hello i ",
    });
    expect(iFix.text).toBe("hello I ");

    const dontFix = mockBackend.evalTestField({
      previousText: "I ",
      nextText: "I dont ",
    });
    expect(dontFix.text).toBe("I don't ");

    const recieveFix = mockBackend.evalTestField({
      previousText: "will ",
      nextText: "will recieve ",
    });
    expect(recieveFix.text).toBe("will receive ");

    const abegUntouched = mockBackend.evalTestField({
      previousText: "please ",
      nextText: "please abeg ",
    });
    expect(abegUntouched.text).toBe("please abeg ");
  });

  it("expands snippets and Yoruba/Igbo diacritic shortcuts and resets buffer on boundary", () => {
    const partial = mockBackend.evalTestField({
      previousText: "",
      nextText: "omw",
    });
    expect(partial.bufferedChars).toBe(3);

    const snippet = mockBackend.evalTestField({
      previousText: "omw",
      nextText: "omw ",
    });
    expect(snippet.text).toBe("On my way! ");
    expect(snippet.bufferedChars).toBe(0);

    const oDot = mockBackend.evalTestField({
      previousText: "",
      nextText: "o. ",
    });
    expect(oDot.text).toBe("ọ ");

    const sDot = mockBackend.evalTestField({
      previousText: "",
      nextText: "s. ",
    });
    expect(sDot.text).toBe("ṣ ");
  });

  it("records Backspace undo into neverCorrect and RAM-only Ledger when enabled", () => {
    mockBackend.setLedgerEnabled(true);

    const fixed = mockBackend.evalTestField({
      previousText: "",
      nextText: "teh ",
    });
    expect(fixed.text).toBe("the ");
    expect(fixed.appliedFix).not.toBeNull();
    expect(mockBackend.getLedger()).toHaveLength(1);
    expect(mockBackend.getLedger()[0].kind).toBe("fixed");

    const undone = mockBackend.evalTestField({
      previousText: fixed.text,
      nextText: "the",
      keyPressed: "Backspace",
      lastAppliedFix: fixed.appliedFix,
    });
    expect(undone.text).toBe("teh ");
    expect(undone.undoNotice).toBe("Got it — I'll leave 'teh' alone");

    const ledger = mockBackend.getLedger();
    expect(ledger).toHaveLength(2);
    expect(ledger[0].kind).toBe("kept");

    // Subsequent typing of 'teh ' is now left alone.
    const secondTry = mockBackend.evalTestField({
      previousText: "",
      nextText: "teh ",
    });
    expect(secondTry.text).toBe("teh ");

    // Disabling Ledger clears entries immediately.
    expect(mockBackend.setLedgerEnabled(false)).toEqual([]);
  });

  it("wipes user state cleanly and exports zero keystrokes", () => {
    mockBackend.addWord("Adebayo");
    mockBackend.upsertSnippet({
      trigger: "hi",
      body: "Hello there",
      allowVars: false,
    });
    mockBackend.setLedgerEnabled(true);
    mockBackend.evalTestField({ previousText: "", nextText: "teh " });

    const exported = mockBackend.exportSettingsJson();
    expect(exported.userWords.some((w) => w.word === "Adebayo")).toBe(true);
    expect(exported.snippets.some((s) => s.trigger === "hi")).toBe(true);

    mockBackend.wipeEverything();
    expect(mockBackend.listWords()).toEqual([]);
    expect(mockBackend.listSnippets()).toEqual([]);
    expect(mockBackend.listApps()).toEqual([]);
    expect(mockBackend.getLedger()).toEqual([]);

    const nullContext = mockBackend.setSimulatedContext({ currentApp: null });
    expect(nullContext.currentApp).toBeNull();
    expect(nullContext.networkActivity).toBe(false);
  });

  it("handles double-word collapse, typographic shortcuts, and settings import round-trip", () => {
    const dbl = mockBackend.evalTestField({
      previousText: "the the",
      nextText: "the the ",
    });
    expect(dbl.text).toBe("the ");

    const dash = mockBackend.evalTestField({
      previousText: "a --",
      nextText: "a -- ",
    });
    expect(dash.text).toBe("a — ");

    const arrow = mockBackend.evalTestField({
      previousText: "a ->",
      nextText: "a -> ",
    });
    expect(arrow.text).toBe("a → ");

    const statusBefore = mockBackend.getStatus();
    expect(statusBefore.fixesApplied).toBeGreaterThanOrEqual(3);

    mockBackend.addWord("Lagosian");
    mockBackend.upsertSnippet({ trigger: "/naira", body: "₦", allowVars: false });
    const exportedJson = JSON.stringify(mockBackend.exportSettingsJson());

    mockBackend.wipeEverything();
    expect(mockBackend.listWords()).toEqual([]);
    expect(mockBackend.getStatus().fixesApplied).toBe(0);

    mockBackend.importSettingsJson(exportedJson);
    expect(mockBackend.listWords().some((w) => w.word === "Lagosian")).toBe(true);
    expect(mockBackend.listSnippets().some((s) => s.trigger === "/naira")).toBe(true);
  });

  it("handles en-GB, split words, contextual fixes, ellipsis, smart punctuation, rich vars, and 70-entry shorthand pack", () => {
    expect(SHORTHAND_PACK).toHaveLength(70);
    expect(new Set(SHORTHAND_PACK.map((s) => s.trigger)).size).toBe(70);

    expect(mockBackend.evalTestField({ previousText: "", nextText: "alot " }).text).toBe("a lot ");
    expect(
      mockBackend.evalTestField({ previousText: "better ", nextText: "better then " }).text,
    ).toBe("better than ");
    expect(
      mockBackend.evalTestField({ previousText: "wait..", nextText: "wait..." }).text,
    ).toBe("wait…");

    // Smart punctuation off by default, works when enabled.
    expect(
      mockBackend.evalTestField({ previousText: "Hello ", nextText: "Hello ," }).text,
    ).toBe("Hello ,");
    mockBackend.setEngineOptions({
      ...mockBackend.getOptions(),
      smartPunctuation: true,
    });
    expect(
      mockBackend.evalTestField({ previousText: "Hello ", nextText: "Hello ," }).text,
    ).toBe("Hello,");

    // Rich snippet vars expand to live year & weekday.
    mockBackend.upsertSnippet({
      trigger: "/stamp",
      body: "{isodate} {day} {year}",
      allowVars: true,
    });
    const stamp = mockBackend.evalTestField({ previousText: "/stamp", nextText: "/stamp " }).text;
    expect(stamp).toMatch(/^\d{4}-\d{2}-\d{2} (Sunday|Monday|Tuesday|Wednesday|Thursday|Friday|Saturday) \d{4} $/);
  });
});
