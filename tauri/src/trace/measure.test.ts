import { expect, test } from "bun:test";
import {
  IDLE_SECONDS,
  buildReport,
  clickToFrame,
  droppedBetween,
  droppedFrames,
  frameGaps,
  settled,
  windowGlassOf,
} from "./measure.ts";

test("the gaps between frames come from their stamps, and only a gap over 25 ms is a dropped frame", () => {
  const gaps = frameGaps([0, 16, 33, 80, 96]);
  expect(gaps).toEqual([16, 17, 47, 16]);
  expect(droppedFrames(gaps)).toBe(1);
  expect(droppedFrames([])).toBe(0);
});

test("the report carries numbers only, rounded, with the idle count apart", () => {
  const report = buildReport(
    [{ step: "aba Ponte", ms: 24, settledMs: 300, droppedFrames: 0 }],
    [0, 16, 60],
    [51.6, 80.2],
    {
      frames: 0,
      animations: 0,
    },
    false,
    "nenhum",
  );
  expect(report).toEqual({
    steps: [{ step: "aba Ponte", ms: 24, settledMs: 300, droppedFrames: 0 }],
    longTasks: [52, 80],
    frames: 3,
    droppedFrames: 1,
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: 0,
    idleAnimations: 0,
    reducedMotion: false,
    windowGlass: "nenhum",
  });
});

test("click to frame counts the first frame that shows the change, timed after its paint", () => {
  const checks = [
    { shown: false, at: 116 },
    { shown: false, at: 133 },
    { shown: true, at: 150 },
    { shown: true, at: 166 },
  ];
  expect(clickToFrame(checks, 100)).toBe(50);
  expect(clickToFrame(checks.slice(0, 2), 100)).toBeNull();
  expect(clickToFrame([], 100)).toBeNull();
  expect(clickToFrame([{ shown: true, at: 99.6 }], 100)).toBe(0);
});

test("a step settles only when no animation is still running", () => {
  expect(settled([])).toBe(true);
  expect(settled([{ playState: "finished" }, { playState: "idle" }])).toBe(true);
  expect(settled([{ playState: "finished" }, { playState: "running" }])).toBe(false);
});

test("a step counts only the frames dropped between its click and the end of its animation", () => {
  const stamps = [0, 16, 32, 80, 96, 112, 200, 216];
  expect(droppedBetween(stamps, 10, 120)).toBe(1);
  expect(droppedBetween(stamps, 90, 220)).toBe(1);
  expect(droppedBetween(stamps, 0, 40)).toBe(0);
});

test("the window glass comes from the mark on the page root, and no mark is Nenhum", () => {
  expect(windowGlassOf(undefined)).toBe("nenhum");
  expect(windowGlassOf("mica")).toBe("mica");
  expect(windowGlassOf("acrylic")).toBe("acrylic");
  expect(windowGlassOf("C:\\Users")).toBe("nenhum");
});
