import { expect, test } from "bun:test";

import { motionIsReduced, REDUCED_MOTION } from "./motion.ts";

const system = (reduce: boolean) => (query: string) => ({
  matches: reduce && query === "(prefers-reduced-motion: reduce)",
});

test("the motion is reduced when the system asks for it, whatever the app chose", () => {
  expect(motionIsReduced({ dataset: {} }, system(true))).toBe(true);
  expect(motionIsReduced({ dataset: { motion: "completo" } }, system(true))).toBe(true);
});

test("the motion is reduced when the app's Motion is Reduced, even with the system's motion on", () => {
  expect(motionIsReduced({ dataset: { motion: REDUCED_MOTION } }, system(false))).toBe(true);
});

test("with neither asking, the motion runs", () => {
  expect(motionIsReduced({ dataset: {} }, system(false))).toBe(false);
  expect(motionIsReduced({ dataset: { motion: "completo" } }, system(false))).toBe(false);
  expect(motionIsReduced({ dataset: { motion: "Reduzido" } }, system(false))).toBe(false);
});
