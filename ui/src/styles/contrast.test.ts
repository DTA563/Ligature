import { describe, expect, it } from "vitest";
import indexHtml from "../../index.html?raw";

interface Rgb {
  r: number;
  g: number;
  b: number;
}

interface Rgba extends Rgb {
  a: number;
}

interface NodeBuiltinProcess {
  getBuiltinModule(id: "node:fs"): {
    readFileSync(path: string, encoding: "utf8"): string;
    readdirSync(path: string): string[];
    statSync(path: string): { isDirectory(): boolean };
  };
  getBuiltinModule(id: "node:path"): {
    dirname(path: string): string;
    join(...paths: string[]): string;
    resolve(...paths: string[]): string;
  };
  getBuiltinModule(id: "node:url"): {
    fileURLToPath(url: string): string;
  };
}

const builtinProcess = (
  globalThis as unknown as { process: NodeBuiltinProcess }
).process;
const fs = builtinProcess.getBuiltinModule("node:fs");
const path = builtinProcess.getBuiltinModule("node:path");
const url = builtinProcess.getBuiltinModule("node:url");

const HERE = path.dirname(url.fileURLToPath(import.meta.url));
const UI_SRC_DIR = path.resolve(HERE, "..");
const TOKENS_CSS = fs.readFileSync(path.resolve(HERE, "tokens.css"), "utf8");

function collectFiles(dir: string): string[] {
  const files: string[] = [];
  for (const entry of fs.readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (fs.statSync(full).isDirectory()) {
      files.push(...collectFiles(full));
    } else {
      files.push(full);
    }
  }
  return files;
}

function parseHexColor(hex: string): Rgb {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length !== 6) {
    throw new Error(`Expected 6-digit hex color, got "${hex}"`);
  }
  return {
    r: Number.parseInt(clean.slice(0, 2), 16),
    g: Number.parseInt(clean.slice(2, 4), 16),
    b: Number.parseInt(clean.slice(4, 6), 16),
  };
}

function parseRgbaColor(raw: string): Rgba {
  const match = raw
    .trim()
    .match(/^rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)$/i);
  if (!match) {
    throw new Error(`Expected rgba(r, g, b, a), got "${raw}"`);
  }
  return {
    r: Number.parseInt(match[1], 10),
    g: Number.parseInt(match[2], 10),
    b: Number.parseInt(match[3], 10),
    a: Number.parseFloat(match[4]),
  };
}

function compositeOver(fg: Rgba, bg: Rgb): Rgb {
  const inv = 1 - fg.a;
  return {
    r: fg.r * fg.a + bg.r * inv,
    g: fg.g * fg.a + bg.g * inv,
    b: fg.b * fg.a + bg.b * inv,
  };
}

function channelToLinear(c: number): number {
  const s = c / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

function relativeLuminance(rgb: Rgb): number {
  const r = channelToLinear(rgb.r);
  const g = channelToLinear(rgb.g);
  const b = channelToLinear(rgb.b);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrastRatio(fg: Rgb, bg: Rgb): number {
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

function extractCssBlockVars(
  css: string,
  selectorPattern: RegExp,
): Record<string, string> {
  const match = css.match(selectorPattern);
  if (!match || !match[1]) {
    throw new Error(`Could not locate CSS block matching ${selectorPattern}`);
  }
  const vars: Record<string, string> = {};
  const varRegex = /(--[a-z0-9-]+)\s*:\s*([^;]+);/gi;
  let m: RegExpExecArray | null = varRegex.exec(match[1]);
  while (m !== null) {
    vars[m[1]] = m[2].trim();
    m = varRegex.exec(match[1]);
  }
  return vars;
}

describe("Paper & Ink WCAG 2.1 contrast & offline CSS invariants", () => {
  const lightVars = extractCssBlockVars(TOKENS_CSS, /:root\s*\{([\s\S]*?)\}/);
  const darkVars = extractCssBlockVars(
    TOKENS_CSS,
    /:root\[data-theme="dark"\]\s*\{([\s\S]*?)\}/,
  );

  const white = parseHexColor("#FFFFFF");
  const black = parseHexColor("#000000");

  it("satisfies WCAG AA (>= 4.5:1) for Light theme solid Paper and composited Pill surfaces", () => {
    const paper = parseHexColor(lightVars["--paper"]);
    const paper2 = parseHexColor(lightVars["--paper-2"]);
    const ink = parseHexColor(lightVars["--ink"]);
    const ink2 = parseHexColor(lightVars["--ink-2"]);
    const glass = parseRgbaColor(lightVars["--glass"]);

    const pillOverWhite = compositeOver(glass, white);
    const pillOverBlack = compositeOver(glass, black);

    const pairs: Array<[string, Rgb, Rgb]> = [
      ["Light --ink on --paper", ink, paper],
      ["Light --ink on --paper-2", ink, paper2],
      ["Light --ink-2 on --paper", ink2, paper],
      ["Light --ink-2 on --paper-2", ink2, paper2],
      ["Light --ink on Pill over #FFFFFF", ink, pillOverWhite],
      ["Light --ink on Pill over #000000", ink, pillOverBlack],
      ["Light --ink-2 on Pill over #FFFFFF", ink2, pillOverWhite],
      ["Light --ink-2 on Pill over #000000", ink2, pillOverBlack],
    ];

    for (const [label, fg, bg] of pairs) {
      const ratio = contrastRatio(fg, bg);
      expect(
        ratio,
        `${label} contrast=${ratio.toFixed(2)}:1`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("satisfies WCAG AA (>= 4.5:1) for Dark theme solid Paper and composited Pill surfaces", () => {
    const paper = parseHexColor(darkVars["--paper"]);
    const paper2 = parseHexColor(darkVars["--paper-2"]);
    const ink = parseHexColor(darkVars["--ink"]);
    const ink2 = parseHexColor(darkVars["--ink-2"]);
    const glass = parseRgbaColor(darkVars["--glass"]);

    const pillOverWhite = compositeOver(glass, white);
    const pillOverBlack = compositeOver(glass, black);

    const pairs: Array<[string, Rgb, Rgb]> = [
      ["Dark --ink on --paper", ink, paper],
      ["Dark --ink on --paper-2", ink, paper2],
      ["Dark --ink-2 on --paper", ink2, paper],
      ["Dark --ink-2 on --paper-2", ink2, paper2],
      ["Dark --ink on Pill over #FFFFFF", ink, pillOverWhite],
      ["Dark --ink on Pill over #000000", ink, pillOverBlack],
      ["Dark --ink-2 on Pill over #FFFFFF", ink2, pillOverWhite],
      ["Dark --ink-2 on Pill over #000000", ink2, pillOverBlack],
    ];

    for (const [label, fg, bg] of pairs) {
      const ratio = contrastRatio(fg, bg);
      expect(
        ratio,
        `${label} contrast=${ratio.toFixed(2)}:1`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("enforces Pill font-size >= 13px, font-weight >= 500, and zero --ink-3 usage", () => {
    for (const selector of [".pill", ".pill-word", ".pill-key", ".pill-action"]) {
      const escaped = selector.replace(".", "\\.");
      const match = TOKENS_CSS.match(
        new RegExp(`${escaped}\\s*\\{([\\s\\S]*?)\\}`),
      );
      expect(match, `Missing CSS rule for ${selector}`).not.toBeNull();
      const body = match![1];

      const sizeMatch = body.match(/font-size\s*:\s*(\d+)px\s*;/);
      expect(sizeMatch, `Missing px font-size in ${selector}`).not.toBeNull();
      expect(Number.parseInt(sizeMatch![1], 10)).toBeGreaterThanOrEqual(13);

      const weightMatch = body.match(/font-weight\s*:\s*(\d+)\s*;/);
      expect(weightMatch, `Missing numeric font-weight in ${selector}`).not.toBeNull();
      expect(Number.parseInt(weightMatch![1], 10)).toBeGreaterThanOrEqual(500);
    }

    expect(TOKENS_CSS).not.toMatch(/var\(\s*--ink-3\s*\)/);
  });

  it("enforces WCAG AA hover accent tokens, zero infinite animations, and global reduced motion", () => {
    const onAccent = parseHexColor(lightVars["--on-accent"]);
    const indigoHover = parseHexColor(lightVars["--indigo-hover"]);
    const vermilionHover = parseHexColor(lightVars["--vermilion-hover"]);
    const darkIndigoHover = parseHexColor(darkVars["--indigo-hover"]);
    const darkVermilionHover = parseHexColor(darkVars["--vermilion-hover"]);

    expect(contrastRatio(onAccent, indigoHover)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(onAccent, vermilionHover)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(onAccent, darkIndigoHover)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(onAccent, darkVermilionHover)).toBeGreaterThanOrEqual(4.5);

    expect(TOKENS_CSS).not.toMatch(/animation(?:-iteration-count)?\s*:[^;]*\binfinite\b/i);
    expect(TOKENS_CSS).toMatch(/@media\s*\(prefers-reduced-motion:\s*reduce\)/);
  });

  it("contains zero external http:// or https:// URLs in UI source, CSS, and index.html", () => {
    expect(indexHtml).not.toMatch(/https?:\/\//i);

    const files = collectFiles(UI_SRC_DIR).filter(
      (file) => !file.endsWith("contrast.test.ts"),
    );
    expect(files.length).toBeGreaterThan(5);

    for (const file of files) {
      const content = fs.readFileSync(file, "utf8");
      if (file.endsWith("mockBackend.ts")) {
        // mockBackend.ts only checks typed strings starting with http:// or https:// to skip URLs.
        const lines = content.split(/\r?\n/);
        for (const line of lines) {
          if (/https?:\/\//i.test(line)) {
            expect(line).toMatch(/startsWith\(["']https?:\/\/["']\)/);
          }
        }
        continue;
      }
      expect(content, `Unexpected external URL in ${file}`).not.toMatch(
        /https?:\/\//i,
      );
    }
  });
});
