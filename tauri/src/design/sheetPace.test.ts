import { expect, test } from "bun:test";
import { FRAME_GAP_MS } from "../trace/measure.ts";
import { LIMITS } from "../../trace/analyze.ts";
import { hasCard, LATE_MS, MOST_LATE, SheetPace, type SheetWord } from "./sheetPace.ts";
import { findPace } from "./windowPace.ts";

function browser(name: unknown, gives = true) {
  const asked: unknown[] = [];
  let freed = 0;
  const gl = {
    getExtension: (what: string) =>
      what === "WEBGL_lose_context"
        ? { loseContext: () => (freed += 1) }
        : name === undefined
          ? null
          : { UNMASKED_RENDERER_WEBGL: 1 },
    getParameter: () => name,
  };
  const canvas = {
    getContext: (...what: unknown[]) => {
      asked.push(what);
      return gives ? gl : null;
    },
  };
  return {
    make: () => canvas as unknown as HTMLCanvasElement,
    asked,
    freed: () => freed,
  };
}

test("a card is one the browser names, and the drawing it asked for is given back", () => {
  const { make, asked, freed } = browser("ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11)");
  expect(hasCard(make)).toBe(true);
  expect(asked).toEqual([["webgl", { failIfMajorPerformanceCaveat: true }]]);
  expect(freed()).toBe(1);
});

test("in doubt there is no card", () => {
  for (const name of [
    "ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11)",
    "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device), SwiftShader driver)",
    "llvmpipe (LLVM 15)",
    "",
    null,
    undefined,
  ])
    expect(hasCard(browser(name).make)).toBe(false);
  expect(hasCard(browser("NVIDIA", false).make)).toBe(false);
  expect(
    hasCard(() => {
      throw new Error("no canvas");
    }),
  ).toBe(false);
});

const told = () => {
  const said: SheetWord[] = [];
  return { said, pace: new SheetPace((word) => said.push(word)) };
};

test("until the browser answers, and without a card, sheets open at once", async () => {
  const { pace, said } = told();
  expect(pace.moves()).toBe(false);
  await findPace(
    pace,
    () => Promise.resolve(false),
    () => false,
  );
  expect(pace.moves()).toBe(false);
  expect(said).toEqual([{ how: "noCard" }]);
  await findPace(
    pace,
    () => Promise.reject(new Error("closed")),
    () => true,
  );
  expect(pace.moves()).toBe(true);
});

test("the forced spring does not ask for a card, and slow frames do not stop it", async () => {
  const { pace, said } = told();
  await findPace(
    pace,
    () => Promise.resolve(true),
    () => false,
  );
  for (let n = 0; n < 3; n += 1) pace.ran([90, 90, 90, 90, 90]);
  expect(pace.moves()).toBe(true);
  expect(said).toEqual([{ how: "first", late: 5, frames: 5 }]);
});

test("the four sheet moves of the trace may be late only as much as the trace admits", () => {
  expect(LATE_MS).toBe(FRAME_GAP_MS);
  expect(MOST_LATE * 4).toBe(LIMITS.droppedFrames);
});
