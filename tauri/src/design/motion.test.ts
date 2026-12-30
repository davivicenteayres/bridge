import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { PRESSABLE } from "./light.ts";

const tokens = readFileSync(new URL("./tokens.css", import.meta.url), "utf8").replaceAll(
  "\r\n",
  "\n",
);
const style = readFileSync(new URL("../style.css", import.meta.url), "utf8").replaceAll(
  "\r\n",
  "\n",
);
const ci = readFileSync(
  new URL("../../../.github/workflows/ci.yml", import.meta.url),
  "utf8",
).replaceAll("\r\n", "\n");
const smoke = readFileSync(
  new URL("../../../scripts/smoke-tauri.ps1", import.meta.url),
  "utf8",
).replaceAll("\r\n", "\n");

function curve(): number[] {
  const match = tokens.match(/--smooth:\s*linear\(([^)]*)\)/);
  expect(match).not.toBeNull();
  return (match?.[1] ?? "").split(",").map((each) => Number(each.trim()));
}

function spring(t: number): number {
  const w = 2 * Math.PI;
  return 1 - (1 + w * t) * Math.exp(-w * t);
}

function declarations(property: "transition" | "animation"): string[] {
  return [...style.matchAll(new RegExp(`\\n\\s+${property}:([^;]+);`, "g"))].map((match) =>
    (match[1] ?? "").replace(/\s+/g, " ").trim(),
  );
}

function keyframes(): string[] {
  return [...style.matchAll(/@keyframes [a-z-]+ \{([\s\S]*?)\n\}/g)].map((match) => match[1] ?? "");
}

test("the curve is SwiftUI's .smooth: a critically damped spring, from 0 to 1, with no bounce", () => {
  const points = curve();
  expect(points.length).toBeGreaterThan(16);
  expect(points[0]).toBe(0);
  expect(points.at(-1)).toBe(1);
  for (const [index, point] of points.entries()) {
    expect(point).toBeGreaterThanOrEqual(points[index - 1] ?? 0);
    expect(point).toBeLessThanOrEqual(1);
    if (index < points.length - 1)
      expect(Math.abs(point - spring(index / (points.length - 1)))).toBeLessThan(0.001);
  }
});

test("every motion runs on the curve or on a spring, with its own time, never a loose number", () => {
  const moving = [...declarations("transition"), ...declarations("animation")].filter(
    (each) => each !== "none !important",
  );
  expect(moving.length).toBeGreaterThanOrEqual(3);
  for (const each of moving) {
    for (const part of each.split(",")) {
      expect(part).toMatch(
        /var\(--smooth-[a-z]+\) var\(--smooth\)|var\(--spring-([a-z]+)-time\) var\(--spring-\1\)/,
      );
      expect(part).not.toMatch(/\d(m?s)\b|ease|cubic-bezier|infinite/);
    }
  }
});

test("only transform and opacity move, so a motion never relayouts the page", () => {
  const moving = declarations("transition").filter((each) => each !== "none !important");
  const properties = moving.flatMap((each) =>
    each.split(",").map((part) => part.trim().split(" ")[0]),
  );
  expect(properties.length).toBeGreaterThanOrEqual(3);
  expect(properties.filter((name) => name !== "opacity" && name !== "transform")).toEqual([]);
  for (const frames of keyframes()) {
    const changed = [...frames.matchAll(/\n\s+([a-z-]+):/g)].map((match) => match[1]);
    expect(changed.every((name) => name === "opacity" || name === "transform")).toBe(true);
  }
});

test("asking for reduced motion turns every transition and animation off", () => {
  const start = style.indexOf("@media (prefers-reduced-motion: reduce) {");
  expect(start).toBeGreaterThanOrEqual(0);
  const block = style.slice(start, style.indexOf("\n}", start));
  expect(block).toMatch(/\*,\s*\*::before,\s*\*::after,\s*::backdrop \{/);
  expect(block).toContain("animation: none !important;");
  expect(block).toContain("transition: none !important;");
});

test("the Motion of the Appearance set to Reduced turns them off too, the same way", () => {
  const start = style.indexOf(':root[data-motion="reduzido"] *,');
  expect(start).toBeGreaterThanOrEqual(0);
  const block = style.slice(start, style.indexOf("\n}", start));
  expect(block).toContain(':root[data-motion="reduzido"] *::before,');
  expect(block).toContain(':root[data-motion="reduzido"] *::after,');
  expect(block).toContain(':root[data-motion="reduzido"] ::backdrop {');
  expect(block).toContain("animation: none !important;");
  expect(block).toContain("transition: none !important;");
});

test("the smoke waits out the longest motion before each print, so the pairs compare still screens", () => {
  const longest = Math.max(
    ...[...tokens.matchAll(/--(?:smooth|spring)-[a-z-]+:\s*([\d.]+)s;/g)].map(
      (match) => Number(match[1]) * 1000,
    ),
  );
  const wait = Number(smoke.match(/\n\$settleMs = (\d+)\n/)?.[1]);
  expect(longest).toBeGreaterThan(0);
  expect(wait).toBeGreaterThan(longest);
  expect(smoke).toContain(
    "function Save-Screen([string]$path, $box = $null) {\n  Start-Sleep -Milliseconds $settleMs",
  );
});

test("CI traces with the Windows animations on, since the runner ships with them off", () => {
  const traces = [...ci.matchAll(/run: \.\/scripts\/trace-tauri\.ps1([^\n]*)\n/g)].map(
    (match) => match[1] ?? "",
  );
  expect(traces.length).toBeGreaterThanOrEqual(3);
  expect(traces.filter((each) => !each.includes("-TurnOnMotion"))).toEqual([]);
});

function rules(): { selectors: string[]; body: string }[] {
  return [...style.matchAll(/\n([^\n{}@][^{}]*)\{([^{}]*)\}/g)].map((match) => ({
    selectors: (match[1] ?? "").split(",").map((each) => each.trim()),
    body: match[2] ?? "",
  }));
}

test("the glass never fades or moves: only what is inside it does, so the blur is not redone each frame", () => {
  const blurred = rules()
    .filter((rule) => rule.body.includes("backdrop-filter"))
    .flatMap((rule) => rule.selectors);
  expect(blurred).toEqual(
    expect.arrayContaining([
      ".over .glass",
      ".ask-dialog .glass",
      ".over",
      ".ask-dialog::backdrop",
    ]),
  );
  const moving = rules()
    .filter((rule) => /\n\s+(transition|animation):(?! none)/.test(rule.body))
    .flatMap((rule) => rule.selectors);
  expect(moving.length).toBeGreaterThanOrEqual(3);
  for (const selector of moving) {
    expect(blurred).not.toContain(selector);
    const inside =
      selector.endsWith("> *") ||
      selector === ".card.request-build > .request-body" ||
      selector === "dialog.ask-dialog .ask-body" ||
      selector === ".card.request-build.leaving" ||
      selector === ".light > span" ||
      PRESSABLE.some((each) => selector === each || selector === `${each}:active:not(:disabled)`) ||
      selector === ".switch::after";
    expect({ selector, inside }).toEqual({ selector, inside: true });
  }
});

test("the build card that leaves fades whole, by opacity only, like the Mac: no card in the page has a blur to redo", () => {
  const leaving = rules().filter((rule) => rule.selectors.includes(".card.request-build.leaving"));
  expect(leaving.map((rule) => rule.body.trim())).toEqual([
    "animation: card-out var(--spring-out-time) var(--spring-out) forwards;",
  ]);
  const out = /@keyframes card-out \{([\s\S]*?)\n\}/.exec(style)?.[1] ?? "";
  expect(out.replaceAll(/\s+/g, " ").trim()).toBe("to { opacity: 0; }");
  const blurred = rules()
    .filter((rule) => rule.body.includes("backdrop-filter"))
    .flatMap((rule) => rule.selectors);
  expect(blurred.filter((selector) => !/^(\.over|\.ask-dialog)/.test(selector))).toEqual([]);
  expect(style).toContain(".request-list > .leaving {\n  position: absolute;");
});

test("in a sheet, a confirmation or the card on top only the content enters: the glass and the blur behind stand still", () => {
  const moving = rules()
    .filter((rule) => /\n\s+(transition|animation):(?! none)/.test(rule.body))
    .flatMap((rule) => rule.selectors);
  expect(moving.filter((selector) => /dialog|\.over|::backdrop/.test(selector))).toEqual([
    "dialog.ask-dialog .ask-body",
    ".over-card > *",
  ]);
  expect(style).not.toContain("@starting-style");
});
