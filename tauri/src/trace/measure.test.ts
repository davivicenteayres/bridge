import { expect, test } from "bun:test";
import { IDLE_SECONDS, buildReport, droppedFrames, frameGaps } from "./measure.ts";

test("the gaps between frames come from their stamps, and only a gap over 25 ms is a dropped frame", () => {
  const gaps = frameGaps([0, 16, 33, 80, 96]);
  expect(gaps).toEqual([16, 17, 47, 16]);
  expect(droppedFrames(gaps)).toBe(1);
  expect(droppedFrames([])).toBe(0);
});

test("the report carries numbers only, rounded, with the idle count apart", () => {
  const report = buildReport([{ step: "aba Ponte", ms: 24 }], [0, 16, 60], [51.6, 80.2], {
    frames: 0,
    animations: 0,
  });
  expect(report).toEqual({
    steps: [{ step: "aba Ponte", ms: 24 }],
    longTasks: [52, 80],
    frames: 3,
    droppedFrames: 1,
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: 0,
    idleAnimations: 0,
  });
});
