import { colorsOf, cssColors } from "../firstOpen/colors.ts";
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import book from "../../../Resources/themes.json";
import { contrast } from "./themes.ts";

const tokens = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");

function defined(css: string): Set<string> {
  return new Set([...css.matchAll(/(--[a-z0-9-]+):/g)].map((match) => match[1] ?? ""));
}

function rule(selector: string): string {
  const start = style.indexOf(`\n${selector} {`);
  expect(start).toBeGreaterThanOrEqual(0);
  return style.slice(start, style.indexOf("}", start));
}

function token(name: string): string {
  const match = tokens.match(new RegExp(`\\n  ${name}:\\s*([^;]+);`));
  expect(match).not.toBeNull();
  return (match?.[1] ?? "").replace(/\s+/g, " ").trim();
}

test("every token the screen uses exists, so a typo never falls back to nothing", () => {
  const known = new Set([
    ...defined(tokens),
    ...defined(style),
    ...Object.keys(cssColors(colorsOf("dark", null))),
  ]);
  const used = [...style.matchAll(/var\((--[a-z0-9-]+)\)/g)].map((match) => match[1] ?? "");
  expect(used.length).toBeGreaterThan(50);
  expect(used.filter((name) => !known.has(name))).toEqual([]);
});

test("the screen has no loose corner, color, text size or font: they live in the tokens", () => {
  const loose = style
    .split("\n")
    .map((line, index) => `${index + 1}: ${line.trim()}`)
    .filter((line) =>
      /#[0-9a-fA-F]{3,8}\b|\b(rgba?|hsla?)\(|border-radius:\s*[0-9]|font-size:\s*[0-9]|font-family:(?!\s*var\()/.test(
        line,
      ),
    );
  expect(loose).toEqual([]);
});

test("the corners are the Mac's: 20 for the big cards, 18 for computers, then 16, 14, 12 and the capsule", () => {
  expect(token("--corner-card")).toBe("20px");
  expect(token("--corner-computer")).toBe("18px");
  expect(token("--corner-panel")).toBe("16px");
  expect(token("--corner-row")).toBe("14px");
  expect(token("--corner-item")).toBe("12px");
  expect(token("--corner-field")).toBe("6px");
  expect(token("--corner-capsule")).toBe("999px");
});

test("the text scale follows the Mac's styles, one Windows px per Mac point down to the callout", () => {
  expect(token("--text-large-title")).toBe("calc(26px * var(--text-scale))");
  expect(token("--text-title")).toBe("calc(22px * var(--text-scale))");
  expect(token("--text-title2")).toBe("calc(17px * var(--text-scale))");
  expect(token("--text-title3")).toBe("calc(15px * var(--text-scale))");
  expect(token("--text-headline")).toBe("calc(13px * var(--text-scale))");
  expect(token("--text-body")).toBe("calc(13px * var(--text-scale))");
  expect(token("--text-callout")).toBe("calc(12px * var(--text-scale))");
});

test("every text size grows with the Text size of the Appearance, and the default scale is 1", () => {
  expect(token("--text-scale")).toBe("1");
  const sizes = [...tokens.matchAll(/\n  (--text-[a-z0-9-]+):\s*([^;]+);/g)].filter(
    (match) => match[1] !== "--text-scale",
  );
  expect(sizes.length).toBe(17);
  expect(
    sizes.filter((match) => !/^calc\([0-9.]+px \* var\(--text-scale\)\)$/.test(match[2] ?? "")),
  ).toEqual([]);
});

test("the font is the Windows system one, Segoe UI Variable, with the display cut for big titles", () => {
  expect(token("--font-text").startsWith('"Segoe UI Variable Text"')).toBe(true);
  expect(token("--font-display").startsWith('"Segoe UI Variable Display"')).toBe(true);
});

test("the Mac's titles take the matching style", () => {
  expect(rule(".page-head h1")).toContain("var(--text-large-title)");
  expect(rule(".preset-head h2")).toContain("var(--text-title)");
  expect(rule(".place .computer-name")).toContain("var(--text-title2)");
  expect(rule(".computer-name")).toContain("var(--text-title3)");
  expect(rule(".settings h2")).toContain("var(--text-headline)");
  expect(rule(".tab")).toContain("var(--text-callout)");
});

test("the glass tints carry the Mac's opacity", () => {
  expect(token("--glass-tint-notice")).toBe("10%");
  expect(token("--glass-tint-success")).toBe("12%");
});

test("the orange question keeps its own tint, apart from the cards'", () => {
  expect(token("--glass-tint-ask")).toBe("12%");
  expect(rule(".glass.tint-orange.ask")).toContain("var(--glass-tint-ask)");
  expect(rule(".glass.tint-orange")).toContain("var(--glass-tint-notice)");
});

test("with the window glass on, the page lets the material through and never blurs on top of it", () => {
  const start = tokens.indexOf("\n:root[data-glass] {");
  expect(start).toBeGreaterThanOrEqual(0);
  const glass = tokens.slice(start, tokens.indexOf("}", start));
  expect(glass).toContain("--backdrop-base: transparent;");
  expect(glass).toContain("--glass-blur: none;");
  expect(token("--backdrop-base")).toBe("Canvas");
  expect(rule("body")).toContain("var(--backdrop-base)");
});

test("the cards in the page never blur what is behind them, and only what floats over the page does", () => {
  for (const selector of [".glass", ".tabs", ".refresh", ".preset-card"])
    expect(rule(selector)).not.toContain("backdrop-filter");
  expect(rule(".over .glass,\n.ask-dialog .glass")).toContain("backdrop-filter: var(--glass-blur)");
  expect(style.match(/var\(--glass-blur\)/g)).toHaveLength(1);
});

test("the cards are the Mac's: almost opaque, white in light and almost black in dark, with a 1 px edge", () => {
  expect(token("--glass")).toBe("light-dark(rgb(255 255 255 / 0.97), rgb(18 16 20 / 0.86))");
  expect(token("--card-border")).toBe("light-dark(rgb(0 0 0 / 0.16), rgb(0 0 0 / 0.4))");
  expect(rule(".glass")).toContain("border: 1px solid var(--card-border);");
  expect(rule(".glass .capsule:not(.primary, .danger)")).toContain("0 0 0 1px var(--card-border)");
  expect(style).not.toContain(".computer.away {");
});

test("rows inside a card are split by the Mac's thin divider, never by the fill", () => {
  expect(token("--divider")).toBe("light-dark(rgb(0 0 0 / 0.08), rgb(255 255 255 / 0.085))");
  expect(style).not.toMatch(/border-top: 1px solid var\(--fill\)/);
  expect(rule(".computer .session-row + .session-row")).toContain("var(--divider)");
  expect(rule(".computer .session-block")).toContain("var(--divider)");
  expect(rule(".glass")).toContain("padding: 14px var(--card-inline);");
  expect(rule(".computer .session-block")).toContain(
    "margin-inline: calc(-1 * var(--card-inline));",
  );
  expect(rule(".computer .session-block .session-row")).toContain(
    "margin-inline: calc(-1 * var(--card-inline));",
  );
  expect(rule(".rows li + li")).toContain("var(--divider)");
  expect(rule(".preset-rows > li + li")).toContain("var(--divider)");
});

function part(color: string, at: number): number {
  return parseInt(color.slice(at, at + 2), 16);
}

function share(css: string, what: RegExp): number {
  return Number(what.exec(css)?.[1]) / 100;
}

function over(top: string, under: string, much: number): string {
  const mix = (at: number): number =>
    Math.round(part(top, at) * much + part(under, at) * (1 - much));
  return `#${[1, 3, 5].map((at) => mix(at).toString(16).padStart(2, "0")).join("")}`;
}

test("text never wears the bright state colors or the faint gray, that do not reach 4.5 (T22769)", () => {
  const faint = [...style.matchAll(/\n([^{}]+) \{([^{}]*)\}/g)]
    .filter((match) =>
      /(^|[\s;])color: var\(--(red|green|orange|accent|tertiary)\)/.test(match[2] ?? ""),
    )
    .map((match) => (match[1] ?? "").trim());
  expect(faint).toEqual([".character .alert", ".preset-card .bolt"]);
});

test("text outside the cards reads at 4.5 in every theme, over the gray of the window glass (T22769)", () => {
  const ink = share(style, /--secondary: color-mix\(in srgb, var\(--ink\) (\d+)%/);
  const base = share(tokens, /--backdrop-base: color-mix\(in srgb, var\(--canvas\) (\d+)%/);
  const low = book.themes.flatMap(({ id, appearance, colors }) => {
    const glass = appearance === "dark" ? "#5c5a60" : "#cdbfd0";
    const page = over(colors.bg, glass, base);
    const ratio = contrast(over(colors.ink, colors["ink-2"], ink), page);
    return ratio >= 4.5 ? [] : [`${id}: ${ratio.toFixed(2)}`];
  });
  expect(book.themes.length).toBeGreaterThan(10);
  expect(low).toEqual([]);
});
