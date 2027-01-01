import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { lights, PRESSABLE, putOutUnder, spotAt } from "./light.ts";

const read = (path: string) =>
  readFileSync(new URL(path, import.meta.url), "utf8").replaceAll("\r\n", "\n");
const style = read("../style.css");

function rule(selectors: string): string {
  const start = style.indexOf(`\n${selectors} {`);
  expect(start).toBeGreaterThanOrEqual(0);
  return style.slice(start, style.indexOf("\n}", start));
}

const box = { left: 100, top: 50, width: 80, height: 30 };

test("the light is centered on the point of the click", () => {
  for (const [x, y] of [
    [100, 50],
    [140, 65],
    [175, 78],
  ] as const) {
    const spot = spotAt(box, x, y);
    expect(box.left + spot.left + spot.size / 2).toBeCloseTo(x, 10);
    expect(box.top + spot.top + spot.size / 2).toBeCloseTo(y, 10);
  }
});

test("the light reaches the farthest corner, wherever the click was", () => {
  expect(spotAt(box, 100, 50).size / 2).toBeCloseTo(Math.hypot(80, 30), 10);
  expect(spotAt(box, 140, 65).size / 2).toBeCloseTo(Math.hypot(40, 15), 10);
});

test("only the main button of the first pointer lights, on a button that works", () => {
  const press = { button: 0, isPrimary: true };
  expect(lights(press, false, false)).toBe(true);
  expect(lights({ ...press, button: 2 }, false, false)).toBe(false);
  expect(lights({ ...press, isPrimary: false }, false, false)).toBe(false);
  expect(lights(press, true, false)).toBe(false);
});

test("reduced motion turns the light off", () => {
  expect(lights({ button: 0, isPrimary: true }, false, true)).toBe(false);
});

test("everything that lights also yields to the press, and comes back on the press spring", () => {
  expect(rule(PRESSABLE.join(",\n"))).toContain(
    "transition: transform var(--spring-press-time) var(--spring-press);",
  );
  const pressed = PRESSABLE.map((each) => `${each}:active:not(:disabled)`).join(",\n");
  expect(rule(pressed)).toContain("transform: scale(var(--press));");
  expect(rule(pressed)).toContain("transition: transform var(--smooth-press) var(--smooth);");
});

test("the switch slides on a spring both ways, and nothing else on it moves", () => {
  expect(rule(".switch::after")).toContain(
    "transition: transform var(--spring-press-time) var(--spring-press);",
  );
  expect(rule('.switch[aria-checked="true"]::after')).toContain("transform: translateX(18px);");
  for (const each of [".switch", '.switch[aria-checked="true"]', ".switch:disabled"]) {
    expect(rule(each)).not.toMatch(/transition|animation/);
  }
});

test("the light stays inside the button, behind its text, and never takes a click", () => {
  const layer = rule(".light");
  expect(layer).toContain("overflow: clip;");
  expect(layer).toContain("border-radius: inherit;");
  expect(layer).toContain("pointer-events: none;");
  expect(layer).toContain("z-index: -1;");
  expect(rule(PRESSABLE.join(",\n"))).toContain("isolation: isolate;");
  expect(rule(PRESSABLE.join(",\n"))).toContain("position: relative;");
});

test("the light leaves the page when it ends or is cut", () => {
  const source = read("./light.ts");
  expect(source).toContain('addEventListener("animationend", gone)');
  expect(source).toContain('addEventListener("animationcancel", gone)');
  expect(read("../main.tsx")).toContain("startLight(document);");
});

test("with reduced motion, the system's or the app's, a pressed button stays its size", () => {
  const still = /button:active:not\(:disabled\) \{\s+transform: none !important;/;
  const system = style.indexOf("@media (prefers-reduced-motion: reduce) {");
  expect(style.slice(system, style.indexOf("\n}", system))).toMatch(still);
  expect(rule(':root[data-motion="reduzido"] button:active:not(:disabled)')).toContain(
    "transform: none !important;",
  );
});

test("a layer that opens puts out the lights under it, so its blur has nothing moving to redo", () => {
  const out: string[] = [];
  const light = (name: string) => ({ name, remove: () => out.push(name) });
  const under = light("under");
  const inside = light("inside");
  putOutUnder({ contains: (each) => each === inside }, [under, inside]);
  expect(out).toEqual(["under"]);
  const layers = read("../shell/windowLayer.ts");
  expect(layers).toContain('putOutUnder(layer, document.querySelectorAll(".light"));');
});

test("the light is not a span, so nothing that reads a button's text by its spans finds it", () => {
  expect(read("./light.ts")).toContain('const layer = document.createElement("i");');
});

test("a pressed button still takes the click up to its edge: only the drawing yields", () => {
  const area = rule(PRESSABLE.map((each) => `${each}:active:not(:disabled)::after`).join(",\n"));
  expect(area).toContain('content: "";');
  expect(area).toContain("position: absolute;");
  expect(area).toContain("inset: calc((1 - 1 / var(--press)) * 50% - 1px);");
});
