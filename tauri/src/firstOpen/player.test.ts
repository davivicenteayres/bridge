import { expect, test } from "bun:test";
import { play, type Screen } from "./player.ts";

function fakeScreen(front = true) {
  let now = 0;
  let next = 1;
  const listeners: (() => void)[] = [];
  const waiting = new Map<number, (stamp: number) => void>();
  const state = { front, watched: true };
  const screen: Screen = {
    now: () => now,
    request: (step) => {
      waiting.set(next, step);
      return next++;
    },
    cancel: (id) => waiting.delete(id),
    inFront: () => state.front,
    watch: (listener) => {
      listeners.push(listener);
      return () => {
        state.watched = false;
      };
    },
  };
  return {
    screen,
    state,
    waiting,
    show: (shown: boolean) => {
      state.front = shown;
      for (const listener of listeners) listener();
    },
    run: (ms: number) => {
      const end = now + ms;
      while (now < end) {
        now += 1000 / 60;
        const steps = [...waiting.values()];
        waiting.clear();
        for (const step of steps) step(now);
      }
    },
  };
}

test("it draws about 30 frames a second on a 60 Hz screen, and all 60 when asked", () => {
  for (const [framesPerSecond, low, high] of [
    [30, 29, 32],
    [60, 59, 62],
  ] as const) {
    const fake = fakeScreen();
    const seen: number[] = [];
    play(fake.screen, { draw: (t) => seen.push(t), still: 5, framesPerSecond });
    fake.run(1000);
    expect(seen.length).toBeGreaterThanOrEqual(low);
    expect(seen.length).toBeLessThanOrEqual(high);
  }
});

test("behind another window or hidden it asks for no frame, and goes on from where it stopped", () => {
  const fake = fakeScreen();
  const seen: number[] = [];
  play(fake.screen, { draw: (t) => seen.push(t), still: 5 });
  fake.run(2000);
  const before = seen.at(-1) ?? 0;
  const count = seen.length;
  fake.show(false);
  expect(fake.waiting.size).toBe(0);
  fake.run(60_000);
  expect(seen.length).toBe(count);
  fake.show(true);
  fake.run(100);
  expect(seen.at(-1) ?? 0).toBeLessThan(before + 0.2);
});

test("opened behind another window it shows the finished drawing, still", () => {
  const fake = fakeScreen(false);
  const seen: number[] = [];
  play(fake.screen, { draw: (t) => seen.push(t), still: 12.6 });
  fake.run(1000);
  expect(seen).toEqual([12.6]);
  expect(fake.waiting.size).toBe(0);
});

test("a drawing with an end stops asking for frames, and leaving the screen stops it too", () => {
  const ended = fakeScreen();
  const seen: number[] = [];
  play(ended.screen, { draw: (t) => seen.push(t), still: 1.5, until: 1.5 });
  ended.run(3000);
  expect(seen.at(-1)).toBe(1.5);
  expect(ended.waiting.size).toBe(0);
  const left = fakeScreen();
  play(left.screen, { draw: () => {}, still: 1 })();
  expect(left.waiting.size).toBe(0);
  expect(left.state.watched).toBe(false);
});
