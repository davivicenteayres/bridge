import { describe, expect, test } from "bun:test";
import { passageOf, startMeter, type Passage } from "./measure.ts";

const every = (gap: number, count: number) =>
  Array.from({ length: count }, (_, index) => ({ stamp: index * gap, ms: 2 }));

describe("the measure of the first opening", () => {
  test("a steady pace drops nothing, at 30 and at 60", () => {
    expect(passageOf(every(1000 / 30, 750), [], 30)).toMatchObject({
      frames: 750,
      droppedFrames: 0,
    });
    expect(passageOf(every(1000 / 60, 1500), [], 60).droppedFrames).toBe(0);
  });

  test("half the pace counts every missing frame", () => {
    expect(passageOf(every(1000 / 30, 11), [], 60).droppedFrames).toBe(10);
  });

  test("it writes once for every 25 seconds drawn, and nothing before", () => {
    const written: Passage[] = [];
    const real = globalThis.PerformanceObserver;
    class Quiet {
      observe() {}
      disconnect() {}
    }
    Object.assign(globalThis, { PerformanceObserver: Quiet });
    try {
      const meter = startMeter(10, (passage) => written.push(passage));
      for (let index = 0; index < 250; index++) meter.drawn(index * 100, 1);
      expect(written).toEqual([]);
      for (let index = 250; index < 520; index++) meter.drawn(index * 100, 1);
      meter.stop();
    } finally {
      Object.assign(globalThis, { PerformanceObserver: real });
    }
    expect(written.map((each) => each.frames)).toEqual([250, 250]);
  });

  test("the cost of a drawing and the long tasks come out as whole numbers", () => {
    const drawn = [1.2345, 9.5, 2].map((ms, index) => ({ stamp: index * 33, ms }));
    expect(passageOf(drawn, [51.4, 80.6], 30)).toMatchObject({
      drawUsMedian: 2000,
      drawUsLongest: 9500,
      longTasks: 2,
      longestTaskMs: 81,
    });
  });
});
