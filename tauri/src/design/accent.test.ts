import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { accentTokens, markAccent, parseAccent, type AccentStyle } from "./accent.ts";

const blue = { onLight: "#005fb8", onDark: "#60cdff" };

function fakeStyle(): AccentStyle & { values: Map<string, string> } {
  const values = new Map<string, string>();
  return {
    values,
    setProperty: (name, value) => {
      values.set(name, value);
    },
    removeProperty: (name) => {
      const before = values.get(name) ?? "";
      values.delete(name);
      return before;
    },
  };
}

test("only two tones of six hex digits come in as the accent", () => {
  expect(parseAccent(blue)).toEqual(blue);
  expect(parseAccent(null)).toBeNull();
  expect(parseAccent({ onLight: "#005fb8" })).toBeNull();
  expect(parseAccent({ onLight: "#005FB8", onDark: "#60cdff" })).toBeNull();
  expect(parseAccent({ onLight: "red", onDark: "#60cdff" })).toBeNull();
  expect(parseAccent({ onLight: "#005fb8;color:red", onDark: "#60cdff" })).toBeNull();
});

test("the page puts the tones on the root, and takes them away when there is none", () => {
  const style = fakeStyle();
  markAccent(style, blue);
  expect(style.values.get(accentTokens.onLight)).toBe("#005fb8");
  expect(style.values.get(accentTokens.onDark)).toBe("#60cdff");
  markAccent(style, null);
  expect(style.values.size).toBe(0);
});

test("the chosen and the on controls take the accent, and the green stays for state", () => {
  const tokens = readFileSync(new URL("./tokens.css", import.meta.url), "utf8")
    .replace(/\s+/g, " ")
    .replace(/\( /g, "(")
    .replace(/ \)/g, ")");
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(tokens).toContain(
    `--accent: light-dark(var(${accentTokens.onLight}, #005fb8), var(${accentTokens.onDark}, #60cdff));`,
  );
  expect(tokens).toContain("--on-accent: light-dark(#fff, #000);");
  const rule = (selector: string) => {
    const start = style.indexOf(`\n${selector} {`);
    expect(start).toBeGreaterThanOrEqual(0);
    return style.slice(start, style.indexOf("}", start));
  };
  expect(rule('.segmented button[aria-pressed="true"]')).toContain("background: var(--accent);");
  expect(rule('.segmented button[aria-pressed="true"]')).toContain("color: var(--on-accent);");
  expect(rule('.switch[aria-checked="true"]')).toContain("background: var(--accent);");
  expect(rule('.window-slider input[type="range"]')).toContain("accent-color: var(--accent);");
  expect(style).not.toContain("AccentColor");
  expect(rule(".dot.green")).toContain("var(--green)");
});

test("the switch has the Mac's size and a white thumb that shows on the dark off track", () => {
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const rule = (selector: string) => {
    const start = style.indexOf(`\n${selector} {`);
    expect(start).toBeGreaterThanOrEqual(0);
    return style.slice(start, style.indexOf("}", start));
  };
  expect(rule(".switch")).toContain("width: 52px;");
  expect(rule(".switch")).not.toContain("var(--fill)");
  expect(rule(".switch::after")).toContain("width: 30px;");
  expect(rule(".switch::after")).toContain("background: var(--switch-thumb);");
  const tokens = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  expect(tokens).toContain("--switch-thumb: #fff;");
  expect(rule('.switch[aria-checked="true"]::after')).not.toContain("background");
});

test("the preset row rules reach only the rows, not a list inside a row like the tool chips", () => {
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(style).not.toMatch(/\.preset-rows li\b/);
  expect(style).toContain("\n.preset-rows > li {");
});

test("the chosen preset takes the accent, not green, and the chosen window mark is bold in the main ink, that reads in every theme", () => {
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const rule = (selector: string) => {
    const start = style.indexOf(`\n${selector} {`);
    expect(start).toBeGreaterThanOrEqual(0);
    return style.slice(start, style.indexOf("}", start));
  };
  const chosen = rule('.preset-card[aria-pressed="true"]');
  expect(chosen).toContain("border-color: color-mix(in srgb, var(--accent) 70%, transparent);");
  expect(chosen).toContain("background: color-mix(in srgb, var(--accent) 18%, var(--glass));");
  const mark = rule(".window-marks .chosen,\n.window-value");
  expect(mark).toContain("color: var(--ink);");
  expect(mark).toContain("font-weight: 700;");
  expect(rule(".tool-chip")).toContain("color: var(--green-text);");
  expect(rule(".preset-new")).toContain("border: 1px dashed var(--secondary);");
  expect(rule(".preset-card:focus-visible,\n.preset-new:focus-visible")).toContain(
    "outline: 2px solid var(--accent);",
  );
});
