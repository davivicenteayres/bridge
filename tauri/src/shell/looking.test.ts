import { expect, test } from "bun:test";
import { atMost, lookWhileShown, type Page, type Timers } from "./looking.ts";

function fakePage(hidden: boolean) {
  let listener: (() => void) | null = null;
  const page: Page & { set: (to: boolean) => void; listening: () => boolean } = {
    hidden: () => hidden,
    onChange: (then) => {
      listener = then;
      return () => {
        listener = null;
      };
    },
    set: (to) => {
      hidden = to;
      listener?.();
    },
    listening: () => listener !== null,
  };
  return page;
}

function fakeTimers() {
  const soon = new Set<() => void>();
  const every = new Set<() => void>();
  const timers: Timers & { tick: () => void; flush: () => void; running: () => number } = {
    soon: (then) => {
      soon.add(then);
      return () => soon.delete(then);
    },
    every: (_ms, then) => {
      every.add(then);
      return () => every.delete(then);
    },
    flush: () => {
      for (const then of soon) {
        soon.delete(then);
        then();
      }
    },
    tick: () => {
      for (const then of every) then();
    },
    running: () => soon.size + every.size,
  };
  return timers;
}

test("with the window shown, it looks right away and then on every tick", () => {
  const page = fakePage(false);
  const timers = fakeTimers();
  let looks = 0;
  lookWhileShown(() => looks++, page, 15_000, timers);
  timers.flush();
  expect(looks).toBe(1);
  timers.tick();
  timers.tick();
  expect(looks).toBe(3);
});

test("with the window hidden, it does not look until it shows, and then it looks right away", () => {
  const page = fakePage(true);
  const timers = fakeTimers();
  let looks = 0;
  lookWhileShown(() => looks++, page, 15_000, timers);
  timers.flush();
  timers.tick();
  expect(looks).toBe(0);
  expect(timers.running()).toBe(0);
  page.set(false);
  timers.flush();
  expect(looks).toBe(1);
});

test("hiding the window stops the looks, and showing it again looks at once", () => {
  const page = fakePage(false);
  const timers = fakeTimers();
  let looks = 0;
  lookWhileShown(() => looks++, page, 15_000, timers);
  timers.flush();
  page.set(true);
  timers.flush();
  timers.tick();
  expect(looks).toBe(1);
  expect(timers.running()).toBe(0);
  page.set(false);
  page.set(false);
  timers.flush();
  timers.tick();
  expect(looks).toBe(3);
});

test("stopping leaves no timer and no listener behind", () => {
  const page = fakePage(false);
  const timers = fakeTimers();
  const stop = lookWhileShown(() => {}, page, 15_000, timers);
  expect(timers.running()).toBe(2);
  stop();
  expect(timers.running()).toBe(0);
  expect(page.listening()).toBe(false);
});

test("with a server that never catches up, it asks a few times and stops, also after hiding and showing", () => {
  const page = fakePage(false);
  const timers = fakeTimers();
  let looks = 0;
  const look = atMost(8, () => looks++);
  lookWhileShown(look, page, 15_000, timers);
  timers.flush();
  for (let n = 0; n < 20; n += 1) timers.tick();
  expect(looks).toBe(8);
  page.set(true);
  page.set(false);
  timers.flush();
  timers.tick();
  expect(looks).toBe(8);
});
