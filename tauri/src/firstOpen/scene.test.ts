import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { reference } from "../../tools/first-open-reference.ts";
import {
  difference,
  lineOf,
  MOMENTS,
  nameOf,
  parseRows,
  rowsOf,
  type Moment,
} from "../../tools/first-open-rows.ts";
import { firstAgent, pairing, welcome } from "./film.ts";
import { hub, hubTime, LOOP } from "./hub.ts";

const file = readFileSync(
  new URL("../../../Tests/shared/first-open.tsv", import.meta.url),
  "utf8",
).replaceAll("\r\n", "\n");
const approved = parseRows(file);

function draw({ scene, calm, t }: Moment) {
  switch (scene) {
    case "hub":
      return hub(t, t, calm);
    case "pairing":
      return pairing(t, calm, "mac");
    case "firstAgent":
      return firstAgent(t, calm, "mac");
    case "welcome":
      return welcome(t, calm);
  }
}

const bars = (clock: number) =>
  hub(LOOP.from, clock, false).flatMap((shape) =>
    shape.kind === "rect" && shape.fill?.kind === "flat" && shape.fill.color === "live"
      ? [shape.w / 68]
      : [],
  );

const words = (shapes: ReturnType<typeof pairing>) =>
  shapes.flatMap((shape) => (shape.kind === "text" ? [shape.text] : []));

test("the shared values are the ones the approved prototype draws", () => {
  expect(reference() === file).toBe(true);
});

for (const moment of MOMENTS) {
  test(`${nameOf(moment)} draws what the prototype draws`, () => {
    const want = approved.get(nameOf(moment)) ?? [];
    expect(want.length).toBeGreaterThan(0);
    expect(difference(want, rowsOf(draw(moment)))).toBeNull();
  });
}

test("a wrong shape does not pass for the approved one", () => {
  const want = approved.get("hub full 6") ?? [];
  const moved = rowsOf(hub(6.1, 6.1, false));
  expect(difference(want, moved)).not.toBeNull();
  expect(difference(want, rowsOf(hub(6, 6, false)).slice(1))).not.toBeNull();
});

for (const calm of [false, true]) {
  test(`the repeat starts on the frame it ends on (${calm ? "calm" : "full"})`, () => {
    for (const clock of [21.5, 30.4, 77]) {
      const end = rowsOf(hub(LOOP.to - 1e-9, clock, calm)).map(lineOf);
      expect(rowsOf(hub(LOOP.from, clock, calm)).map(lineOf)).toEqual(end);
    }
  });
}

test("the bridges are built once, and only the swap repeats", () => {
  expect(hubTime(3)).toBe(3);
  expect(hubTime(LOOP.to)).toBe(LOOP.from);
  for (let elapsed = LOOP.to; elapsed < 200; elapsed += 0.37) {
    expect(hubTime(elapsed)).toBeGreaterThanOrEqual(LOOP.from);
    expect(hubTime(elapsed)).toBeLessThan(LOOP.to);
  }
});

test("the progress bars go around instead of staying full", () => {
  expect(
    bars(60)
      .slice(0, 7)
      .every((share) => share >= 0 && share < 1),
  ).toBe(true);
  expect(bars(60)).not.toEqual(bars(61));
});

test("on Windows the film is seen from the Windows", () => {
  expect(words(firstAgent(5, false, "windows"))).toContain("Este Windows");
  expect(words(firstAgent(5, false, "windows"))).not.toContain("Este Mac");
  expect(
    words(pairing(9, false, "windows")).filter((each) => /^(Mac|Windows)$/.test(each)),
  ).toEqual(["Windows", "Mac"]);
});
