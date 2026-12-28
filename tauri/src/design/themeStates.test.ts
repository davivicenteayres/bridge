import { expect, test } from "bun:test";
import {
  hueGap,
  hueOf,
  inHueBand,
  parseThemeBook,
  pillStates,
  stateHues,
  stateNumbers,
  stateProblems,
  type ColorTheme,
} from "./themes.ts";

const file: unknown = await Bun.file(
  new URL("../../../Resources/themes.json", import.meta.url),
).json();
const themes = parseThemeBook(file)?.themes ?? [];

test("the states keep their sense in all 44 themes, on both sides (spec #9771)", () => {
  expect(themes).toHaveLength(44);
  expect(new Set(themes.map((theme) => theme.appearance))).toEqual(new Set(["dark", "light"]));
  for (const theme of themes) expect([theme.id, stateProblems(theme)]).toEqual([theme.id, []]);
});

test("the three hue bands do not touch, so a state cannot pass for another", () => {
  for (const state of pillStates) {
    const [from, to] = stateHues[state];
    for (const other of pillStates.filter((item) => item !== state)) {
      expect(inHueBand(from, stateHues[other])).toBe(false);
      expect(inHueBand((to + 359) % 360, stateHues[other])).toBe(false);
    }
  }
});

test("the hue is the HSL one, and the gap goes the short way round the wheel", () => {
  expect(hueOf("#ff0000")).toBe(0);
  expect(Math.round(hueOf("#00ff00"))).toBe(120);
  expect(Math.round(hueOf("#ff9f0a"))).toBe(36);
  expect(hueOf("#808080")).toBe(0);
  expect(hueGap(350, 10)).toBe(20);
  expect(inHueBand(350, stateHues.alert)).toBe(true);
  expect(inHueBand(10, stateHues.alert)).toBe(true);
  expect(inHueBand(40, stateHues.alert)).toBe(false);
});

const found = themes.find((theme) => theme.id === "channels-dark");
if (found === undefined) throw new Error("sem o tema channels-dark");
const base: ColorTheme = found;

function swapped(colors: Record<string, string>): ColorTheme {
  return { ...base, colors: { ...base.colors, ...colors } };
}

test("a theme whose working state turns orange, or whose two warm states merge, says so", () => {
  expect(stateProblems(swapped({ live: "#ff9f0a" }))).toEqual([
    "live: matiz 36°, fora da faixa 65°–170°",
    "dois estados a 1° um do outro, abaixo de 15°",
  ]);
  expect(stateProblems(swapped({ decide: "#ff6a1f", alert: "#ff5a1f" }))).toContain(
    "dois estados a 4° um do outro, abaixo de 15°",
  );
});

test("a state too pale for the card says so, even when its text was pulled to the ink", () => {
  const paper = { "bg-2": "#ffffff", ink: "#000000", decide: "#a05a00", alert: "#c01810" };
  expect(stateProblems(swapped({ ...paper, live: "#5fd47f" }))).toEqual([
    "cor de estado sobre o cartão: 1,87:1, abaixo de 3,00:1",
  ]);
});

test("a pill text that fades into the card says so", () => {
  const faded = stateProblems(swapped({ "bg-2": "#2fa04f", live: "#30b158" }));
  expect(faded.some((line) => line.startsWith("texto de selo sobre o cartão:"))).toBe(true);
});

test("the text on the accent always reaches 4.5:1, because the code picks black or white, whichever reads better", () => {
  let worst = Infinity;
  for (let level = 0; level <= 255; level += 1) {
    const gray = `#${level.toString(16).padStart(2, "0").repeat(3)}`;
    worst = Math.min(worst, stateNumbers(swapped({ accent: gray })).onAccent);
  }
  expect(worst).toBeGreaterThanOrEqual(4.5);
  expect(worst).toBeLessThan(4.7);
});
