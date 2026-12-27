import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { Pill } from "./components/Pill";
import { mockBackend } from "./ipc/mockBackend";
import { useCountUp } from "./motion";

function setQuery(search: string): void {
  window.history.replaceState({}, "", `/${search}`);
}

describe("Ligature Paper & Ink UI", () => {
  beforeEach(() => {
    mockBackend.reset();
    window.localStorage.clear();
    document.documentElement.removeAttribute("data-theme");
    document.documentElement.classList.remove("dyslexia-mode");
    setQuery("");
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("walks through first-run onboarding (Try it first -> Test field -> Settings)", async () => {
    render(<App />);

    expect(
      screen.getByText(/I fix small typing mistakes in any app/i),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/I read keystrokes only to fix words\. I never save or send them\./i),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Try it first" }));

    expect(
      await screen.findByRole("heading", { name: "Try Ligature locally" }),
    ).toBeInTheDocument();

    const input = screen.getByPlaceholderText(/Type here to test offline fixes/i);
    fireEvent.change(input, { target: { value: "teh " } });
    await waitFor(() => {
      expect(input).toHaveValue("the ");
    });

    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(
      await screen.findByRole("heading", { name: "Home & Ledger" }),
    ).toBeInTheDocument();
  });

  it("navigates all 6 Settings screens and replays onboarding from About", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Home & Ledger" }),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Apps" }));
    expect(screen.getByRole("heading", { name: "Apps" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Dictionary" }));
    expect(
      screen.getByRole("heading", { name: "Dictionary & Snippets" }),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Behaviour" }));
    expect(
      screen.getByRole("heading", { name: "Behaviour & Appearance" }),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Privacy" }));
    expect(
      screen.getByRole("heading", { name: "Privacy & Memory" }),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "About" }));
    expect(
      screen.getByRole("heading", { name: "About Ligature" }),
    ).toBeInTheDocument();
    expect(screen.getByText(/MIT \/ Apache-2\.0/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Replay first-run tour" }));
    expect(
      screen.getByText(/I fix small typing mistakes in any app/i),
    ).toBeInTheDocument();
  });

  it("handles Test field 'teh ' fix, Backspace undo, and RAM-only Ledger entries", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    const ledgerSwitch = await screen.findByRole("switch", {
      name: /Keep a short list of recent fixes in memory/i,
    });
    fireEvent.click(ledgerSwitch);

    const input = screen.getByPlaceholderText(/Type here to test offline fixes/i);
    fireEvent.change(input, { target: { value: "teh " } });

    await waitFor(() => {
      expect(input).toHaveValue("the ");
    });

    const ledgerList = await screen.findByRole("list", {
      name: "Recent fixes ledger",
    });
    expect(within(ledgerList).getByText("teh")).toBeInTheDocument();
    expect(within(ledgerList).getByText("the")).toBeInTheDocument();

    // Press Backspace immediately to undo and learn 'teh'.
    fireEvent.keyDown(input, { key: "Backspace" });
    fireEvent.change(input, { target: { value: "the" } });

    await waitFor(() => {
      expect(input).toHaveValue("teh ");
    });
    expect(
      screen.getByText("Got it — I'll leave 'teh' alone"),
    ).toBeInTheDocument();
    expect(within(ledgerList).getByText(/Kept/i)).toBeInTheDocument();
  });

  it("supports Pill Tab accept, Esc dismiss, and standalone routes", async () => {
    vi.useFakeTimers();
    const onAccept = vi.fn();
    const onDismiss = vi.fn();

    const { rerender } = render(
      <Pill
        candidate="the"
        visible
        announcePolite
        onAccept={onAccept}
        onDismiss={onDismiss}
      />,
    );

    const pillRegion = screen.getByRole("status", { name: "Suggestion: the" });
    expect(pillRegion).toHaveAttribute("aria-live", "polite");

    fireEvent.keyDown(window, { key: "Tab" });
    act(() => {
      vi.advanceTimersByTime(180);
    });
    expect(onAccept).toHaveBeenCalledTimes(1);

    rerender(
      <Pill
        candidate="receive"
        visible
        announcePolite={false}
        onAccept={onAccept}
        onDismiss={onDismiss}
      />,
    );
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onDismiss).toHaveBeenCalledTimes(1);
    vi.useRealTimers();

    // Verify standalone routes render cleanly.
    setQuery("?view=contrast");
    const { unmount } = render(<App />);
    expect(screen.getByTestId("backdrop-white")).toBeInTheDocument();
    expect(screen.getByTestId("backdrop-black")).toBeInTheDocument();
    expect(screen.getByTestId("backdrop-noisy")).toBeInTheDocument();
    unmount();

    setQuery("?view=tray");
    render(<App />);
    expect(
      await screen.findByRole("complementary", { name: "Ligature tray flyout" }),
    ).toBeInTheDocument();
  });

  it("filters Apps, switches per-app mode, and adds a new rule", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    fireEvent.click(await screen.findByRole("button", { name: "Apps" }));

    const searchInput = screen.getByLabelText("Search per-app rules");
    fireEvent.change(searchInput, { target: { value: "notepad" } });

    const rulesList = screen.getByRole("list", { name: "Per-app rules" });
    expect(within(rulesList).getByText("notepad.exe")).toBeInTheDocument();
    expect(within(rulesList).queryByText("code.exe")).not.toBeInTheDocument();

    const notepadGroup = within(rulesList).getByRole("group", {
      name: "Mode for notepad.exe",
    });
    fireEvent.click(within(notepadGroup).getByRole("button", { name: "Suggest" }));
    await waitFor(() => {
      expect(
        within(notepadGroup).getByRole("button", { name: "Suggest" }),
      ).toHaveAttribute("aria-pressed", "true");
    });

    fireEvent.change(searchInput, { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Executable name"), {
      target: { value: "obsidian.exe" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add app rule" }));

    await waitFor(() => {
      expect(within(rulesList).getByText("obsidian.exe")).toBeInTheDocument();
    });
  });

  it("manages personal words and plain-text snippets safely in Dictionary", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    fireEvent.click(await screen.findByRole("button", { name: "Dictionary" }));

    fireEvent.change(screen.getByLabelText("Add personal word"), {
      target: { value: "Lagosian" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add word" }));

    const wordsList = await screen.findByRole("list", { name: "Personal words" });
    expect(within(wordsList).getByText("Lagosian")).toBeInTheDocument();

    fireEvent.click(
      within(wordsList).getByRole("button", { name: "Remove word Lagosian" }),
    );
    await waitFor(() => {
      expect(within(wordsList).queryByText("Lagosian")).not.toBeInTheDocument();
    });

    fireEvent.change(screen.getByLabelText("Trigger"), {
      target: { value: "xss" },
    });
    fireEvent.change(screen.getByLabelText("Expansion text"), {
      target: { value: "<img src=x onerror=alert(1)> {date}" },
    });
    fireEvent.click(
      screen.getByRole("switch", {
        name: /Allow \{date\}, \{time\}, \{clipboard\} variables/i,
      }),
    );

    const preview = screen.getByTestId("snippet-live-preview");
    expect(preview.textContent).toContain("<img src=x onerror=alert(1)>");
    expect(preview.querySelector("img")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Save snippet" }));
    const snippetList = await screen.findByRole("list", { name: "Saved snippets" });
    expect(within(snippetList).getByText("xss")).toBeInTheDocument();

    fireEvent.click(
      within(snippetList).getByRole("button", { name: "Remove snippet xss" }),
    );
    await waitFor(() => {
      expect(within(snippetList).queryByText("xss")).not.toBeInTheDocument();
    });
  });

  it("applies Theme and Dyslexia attributes in Behaviour and confirms Forget everything in Privacy", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    fireEvent.click(await screen.findByRole("button", { name: "Behaviour" }));
    fireEvent.click(screen.getByRole("button", { name: "Dark" }));
    await waitFor(() => {
      expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    });

    fireEvent.click(
      screen.getByRole("switch", { name: /Dyslexia-friendly typography/i }),
    );
    await waitFor(() => {
      expect(document.documentElement.classList.contains("dyslexia-mode")).toBe(
        true,
      );
    });

    const startupSwitch = screen.getByRole("switch", {
      name: /Start Ligature with Windows/i,
    });
    expect(startupSwitch).toHaveAttribute("aria-checked", "true");
    fireEvent.click(startupSwitch);
    await waitFor(() => {
      expect(startupSwitch).toHaveAttribute("aria-checked", "false");
    });

    fireEvent.click(screen.getByRole("button", { name: "Privacy" }));
    expect(screen.getByTestId("memory-readout")).toHaveTextContent(
      "Right now in memory: the last 0 characters",
    );
    expect(screen.getByText("Network activity: none")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Preview settings JSON" }));
    expect(await screen.findByTestId("export-json-preview")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Forget everything" }));
    const dialog = screen.getByRole("dialog", { name: "Forget everything?" });
    fireEvent.click(
      within(dialog).getByRole("button", { name: "Yes, forget everything" }),
    );

    await waitFor(() => {
      expect(
        screen.getByText(/All local words, snippets, app rules, and RAM history have been wiped/i),
      ).toBeInTheDocument();
    });
  });

  it("enforces switch ARIA semantics, modal Escape/focus restoration, arrow-key nav focus, and reduced-motion Pill", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    // 1. ToggleSwitch has aria-checked and NO invalid aria-pressed.
    const typingSwitch = await screen.findByRole("switch", {
      name: /Typing assistance/i,
    });
    expect(typingSwitch).toHaveAttribute("aria-checked");
    expect(typingSwitch).not.toHaveAttribute("aria-pressed");

    // 2. Sidebar ArrowDown updates active tab AND moves DOM focus.
    const homeNav = screen.getByRole("button", { name: "Home & Ledger" });
    homeNav.focus();
    fireEvent.keyDown(homeNav, { key: "ArrowDown" });
    const appsNav = screen.getByRole("button", { name: "Apps" });
    expect(document.activeElement).toBe(appsNav);
    expect(screen.getByRole("heading", { name: "Apps" })).toBeInTheDocument();

    // 3. GlassModal closes on Escape immediately and restores focus on close.
    fireEvent.click(screen.getByRole("button", { name: "Privacy" }));
    const wipeTrigger = screen.getByRole("button", { name: "Forget everything" });
    wipeTrigger.focus();
    fireEvent.click(wipeTrigger);
    expect(
      screen.getByRole("dialog", { name: "Forget everything?" }),
    ).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(
      screen.queryByRole("dialog", { name: "Forget everything?" }),
    ).not.toBeInTheDocument();
    expect(document.activeElement).toBe(wipeTrigger);

    // 4. Pill cancels accept timer on hide and accepts immediately under reduced motion.
    vi.useFakeTimers();
    const onAccept = vi.fn();
    const onDismiss = vi.fn();
    const { rerender } = render(
      <Pill
        candidate="the"
        visible
        onAccept={onAccept}
        onDismiss={onDismiss}
      />,
    );
    fireEvent.keyDown(window, { key: "Tab" });
    rerender(
      <Pill
        candidate="the"
        visible={false}
        onAccept={onAccept}
        onDismiss={onDismiss}
      />,
    );
    act(() => {
      vi.advanceTimersByTime(300);
    });
    expect(onAccept).not.toHaveBeenCalled();

    const originalMatchMedia = window.matchMedia;
    window.matchMedia = vi.fn().mockImplementation((query: string) => ({
      matches: query.includes("prefers-reduced-motion"),
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    }));

    try {
      rerender(
        <Pill
          candidate="receive"
          visible
          onAccept={onAccept}
          onDismiss={onDismiss}
        />,
      );
      fireEvent.keyDown(window, { key: "Tab" });
      expect(onAccept).toHaveBeenCalledTimes(1);
    } finally {
      window.matchMedia = originalMatchMedia;
      vi.useRealTimers();
    }
  });

  it("renders multi-candidate Pill badge & alternatives and adds starter snippets", async () => {
    const onAccept = vi.fn();
    const onDismiss = vi.fn();
    render(
      <Pill
        candidate="disappointed"
        alternatives={["disappointing", "disappear"]}
        kind="completion"
        visible
        onAccept={onAccept}
        onDismiss={onDismiss}
      />,
    );
    expect(screen.getByText("Complete")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Accept alternative disappointing" })).toBeInTheDocument();
    expect(screen.getByText("Ctrl+2")).toBeInTheDocument();
    expect(screen.getByText("Ctrl+3")).toBeInTheDocument();

    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Dictionary" }));
    fireEvent.click(screen.getByRole("button", { name: "Add starter snippets" }));
    expect(await screen.findByText("/naira")).toBeInTheDocument();
    expect(screen.getByText("₦")).toBeInTheDocument();
  });

  it("jumps useCountUp straight to target under prefers-reduced-motion", () => {
    const originalMatchMedia = window.matchMedia;
    window.matchMedia = vi.fn().mockImplementation((query: string) => ({
      matches: query.includes("prefers-reduced-motion"),
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    }));

    function CounterProbe({ value }: { value: number }) {
      const shown = useCountUp(value, 600);
      return <span data-testid="counter-probe">{shown}</span>;
    }

    try {
      const { rerender } = render(<CounterProbe value={0} />);
      expect(screen.getByTestId("counter-probe")).toHaveTextContent("0");
      rerender(<CounterProbe value={42} />);
      expect(screen.getByTestId("counter-probe")).toHaveTextContent("42");
    } finally {
      window.matchMedia = originalMatchMedia;
    }
  });

  it("promotes Ledger Kept words, toggles en-GB and smart punctuation, and manages the 70-entry shorthand pack", async () => {
    window.localStorage.setItem("ligature.onboardingDone", "1");
    render(<App />);

    const ledgerSwitch = await screen.findByRole("switch", {
      name: /Keep a short list of recent fixes in memory/i,
    });
    fireEvent.click(ledgerSwitch);

    const input = screen.getByPlaceholderText(/Type here to test offline fixes/i);
    fireEvent.change(input, { target: { value: "teh " } });
    await waitFor(() => expect(input).toHaveValue("the "));
    fireEvent.keyDown(input, { key: "Backspace" });
    fireEvent.change(input, { target: { value: "the" } });
    await waitFor(() => expect(input).toHaveValue("teh "));

    const promoteBtn = await screen.findByRole("button", {
      name: "Save teh to personal dictionary",
    });
    fireEvent.click(promoteBtn);
    await waitFor(() => expect(screen.getByText("Saved")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Dictionary" }));
    const wordsList = await screen.findByRole("list", { name: "Personal words" });
    expect(within(wordsList).getByText("teh")).toBeInTheDocument();

    const enGbSwitch = screen.getByRole("switch", {
      name: /British \/ Commonwealth English/i,
    });
    expect(enGbSwitch).toHaveAttribute("aria-checked", "true");
    fireEvent.click(enGbSwitch);
    await waitFor(() => expect(enGbSwitch).toHaveAttribute("aria-checked", "false"));

    fireEvent.click(screen.getByRole("button", { name: "Add shorthand pack (70)" }));
    // Default mock snippets already include `omw` and `brb`, so 68 new entries are added.
    expect(await screen.findByText(/Added 68 shorthand expansions/i)).toBeInTheDocument();
    const filterInput = screen.getByLabelText(/Filter snippets/i);
    fireEvent.change(filterInput, { target: { value: "tmrw" } });
    const snippetList = screen.getByRole("list", { name: "Saved snippets" });
    expect(within(snippetList).getByText("tomorrow")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Remove shorthand pack" }));
    expect(await screen.findByText(/Removed 70 shorthand expansions/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Behaviour" }));
    const smartPunct = screen.getByRole("switch", {
      name: /Smart punctuation spacing/i,
    });
    expect(smartPunct).toHaveAttribute("aria-checked", "false");
    fireEvent.click(smartPunct);
    await waitFor(() => expect(smartPunct).toHaveAttribute("aria-checked", "true"));
  });
});
