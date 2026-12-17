import { expect, test } from "bun:test";
import {
  lookWhileShown,
  parseShellStatus,
  statusLook,
  type Page,
  type ShellStatus,
  type Timers,
} from "./status.ts";

test("the core's answer becomes a status only with both flags", () => {
  expect(parseShellStatus({ demo: true, channels: false })).toEqual({
    demo: true,
    channels: false,
  });
  expect(parseShellStatus({ demo: false, channels: true })).toEqual({
    demo: false,
    channels: true,
  });
  expect(parseShellStatus({ demo: "sim", channels: true })).toBeNull();
  expect(parseShellStatus({ demo: false })).toBeNull();
  expect(parseShellStatus([true, true])).toBeNull();
  expect(parseShellStatus(null)).toBeNull();
});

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

test("with the window shown, the status is read right away and then on every tick", () => {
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

test("with the window hidden, nothing is read until it shows, and then it reads right away", () => {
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

test("hiding the window stops the reads, and showing it again reads at once", () => {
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

test("the status changes only when the core's answer changes, so an idle window does not redraw", async () => {
  const answers: unknown[] = [
    { demo: false, channels: true },
    { demo: false, channels: true },
    { demo: false, channels: false },
    "torto",
    { demo: false, channels: false },
    { demo: false, channels: true },
  ];
  const kept: ShellStatus[] = [];
  const look = statusLook({ read: async () => answers.shift() }, (status) => kept.push(status));
  for (let i = 0; i < 6; i++) await look();
  expect(kept).toEqual([
    { demo: false, channels: true },
    { demo: false, channels: false },
    { demo: false, channels: true },
  ]);
});

test("a failed read or a closed window keeps what the footer already had", async () => {
  const kept: ShellStatus[] = [];
  let alive = true;
  let fail = true;
  const look = statusLook(
    {
      read: async () => {
        if (fail) throw new Error("sem núcleo");
        return { demo: true, channels: false };
      },
    },
    (status) => kept.push(status),
    () => alive,
  );
  await look();
  expect(kept).toEqual([]);
  fail = false;
  alive = false;
  await look();
  expect(kept).toEqual([]);
  alive = true;
  await look();
  expect(kept).toEqual([{ demo: true, channels: false }]);
});
