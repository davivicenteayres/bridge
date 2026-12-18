import { expect, test } from "bun:test";
import { watchVisibility, type Page } from "./visibility.ts";

function fakePage(): { page: Page; change: (hidden: boolean) => void; listening: () => number } {
  const listeners = new Set<() => void>();
  const page: Page = {
    hidden: false,
    addEventListener: (_type, listener) => listeners.add(listener),
    removeEventListener: (_type, listener) => listeners.delete(listener),
  };
  return {
    page,
    change: (hidden) => {
      page.hidden = hidden;
      for (const listener of listeners) listener();
    },
    listening: () => listeners.size,
  };
}

test("the core hears how the page starts and every change after that", () => {
  const { page, change } = fakePage();
  const told: boolean[] = [];
  watchVisibility(page, (hidden) => told.push(hidden));
  expect(told).toEqual([false]);
  change(true);
  change(false);
  expect(told).toEqual([false, true, false]);
});

test("a page that starts hidden says so at once", () => {
  const { page } = fakePage();
  page.hidden = true;
  const told: boolean[] = [];
  watchVisibility(page, (hidden) => told.push(hidden));
  expect(told).toEqual([true]);
});

test("after the watch ends nothing more is told", () => {
  const { page, change, listening } = fakePage();
  const told: boolean[] = [];
  const stop = watchVisibility(page, (hidden) => told.push(hidden));
  expect(listening()).toBe(1);
  stop();
  expect(listening()).toBe(0);
  change(true);
  expect(told).toEqual([false]);
});
