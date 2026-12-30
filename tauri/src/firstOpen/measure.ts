import { invoke } from "@tauri-apps/api/core";

export type Drawn = { stamp: number; ms: number };

export type Passage = {
  framesPerSecond: number;
  seconds: number;
  frames: number;
  droppedFrames: number;
  drawUsMedian: number;
  drawUsLongest: number;
  longTasks: number;
  longestTaskMs: number;
};

export const PASSAGE_SECONDS = 25;

const us = (ms: number | undefined) => Math.round((ms ?? 0) * 1000);

export function passageOf(
  drawn: readonly Drawn[],
  tasks: readonly number[],
  framesPerSecond: number,
  seconds = PASSAGE_SECONDS,
): Passage {
  const gap = 1000 / framesPerSecond;
  const costs = drawn.map((each) => each.ms).toSorted((a, b) => a - b);
  let droppedFrames = 0;
  for (const [index, each] of drawn.entries()) {
    const before = drawn[index - 1];
    if (before) droppedFrames += Math.max(0, Math.round((each.stamp - before.stamp) / gap) - 1);
  }
  return {
    framesPerSecond,
    seconds,
    frames: drawn.length,
    droppedFrames,
    drawUsMedian: us(costs[Math.floor(costs.length / 2)]),
    drawUsLongest: us(costs.at(-1)),
    longTasks: tasks.length,
    longestTaskMs: Math.round(Math.max(0, ...tasks)),
  };
}

export type Meter = { drawn: (stamp: number, ms: number) => void; stop: () => void };

export function startMeter(
  framesPerSecond: number,
  write: (passage: Passage) => void = (passage) => {
    invoke("first_open_passage", { passage }).catch(() => undefined);
  },
): Meter {
  let drawn: Drawn[] = [];
  let tasks: number[] = [];
  const watcher = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) tasks.push(entry.duration);
  });
  watcher.observe({ type: "longtask" });
  return {
    drawn: (stamp, ms) => {
      const first = drawn[0];
      if (first && stamp - first.stamp >= PASSAGE_SECONDS * 1000) {
        write(passageOf(drawn, tasks, framesPerSecond));
        drawn = [];
        tasks = [];
      }
      drawn.push({ stamp, ms });
    },
    stop: () => watcher.disconnect(),
  };
}
