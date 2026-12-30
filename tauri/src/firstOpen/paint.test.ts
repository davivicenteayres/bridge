import { expect, test } from "bun:test";
import { runOf } from "./paint.ts";
import type { Point, Shape } from "./shapes.ts";

const from: Point = [0, 0];
const to: Point = [10, 0];

const line = (x: number, change: { alpha?: number; width?: number; from?: Point } = {}): Shape => ({
  kind: "poly",
  closed: false,
  points: [
    [x, 0],
    [x, 5],
  ],
  stroke: {
    kind: "line",
    from: change.from ?? from,
    to,
    start: "live",
    end: "liveEnd",
    alpha: change.alpha ?? 0.4,
  },
  width: change.width ?? 1,
});

test("neighbour lines that look the same are painted in one stroke", () => {
  expect(runOf([line(1), line(2), line(3)], 0)).toBe(3);
  expect(runOf([line(1), line(2), line(3)], 1)).toBe(2);
});

test("a line of another look, or of another bridge, starts a new stroke", () => {
  expect(runOf([line(1), line(2, { alpha: 0.5 })], 0)).toBe(1);
  expect(runOf([line(1), line(2, { width: 2 })], 0)).toBe(1);
  expect(runOf([line(1), line(2, { from: [0, 0] })], 0)).toBe(1);
  expect(runOf([{ kind: "ellipse", x: 0, y: 0, rx: 1, ry: 1 }, line(2)], 0)).toBe(1);
});
