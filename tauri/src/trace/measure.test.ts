import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
  IDLE_SECONDS,
  ROUTE_STEPS,
  buildReport,
  clickToFrame,
  droppedFrames,
  frameGaps,
} from "./measure.ts";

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

test("the page walks the same route the core accepts, through Presets and back to Agents", () => {
  const core = readFileSync(new URL("../../core/src/trace.rs", import.meta.url), "utf8");
  const block = core.slice(
    core.indexOf("pub const ROUTE"),
    core.indexOf("];", core.indexOf("pub const ROUTE")),
  );
  const names = [...block.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  expect(names).toEqual([...ROUTE_STEPS]);
  expect(ROUTE_STEPS.slice(-3)).toEqual([
    "aba Presets",
    "escolher outro preset",
    "voltar à aba Agentes",
  ]);
});
