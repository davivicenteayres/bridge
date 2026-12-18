import { expect, test } from "bun:test";
import { refresher } from "./refresh.ts";

function heldLook() {
  let calls = 0;
  let finish: (() => void) | null = null;
  const look = () => {
    calls += 1;
    return new Promise<void>((done) => {
      finish = done;
    });
  };
  return { look, calls: () => calls, finish: () => finish?.() };
}

test("a click looks at every computer right away, and the button comes back when they answer", async () => {
  const refresh = refresher();
  const here = heldLook();
  const mac = heldLook();
  refresh.join(here.look);
  refresh.join(mac.look);
  const round = refresh.now();
  expect(here.calls()).toBe(1);
  expect(mac.calls()).toBe(1);
  expect(refresh.looking()).toBe(true);
  here.finish();
  await Promise.resolve();
  expect(refresh.looking()).toBe(true);
  mac.finish();
  await round;
  expect(refresh.looking()).toBe(false);
});

test("two clicks in a row don't look twice at the same time", async () => {
  const refresh = refresher();
  const here = heldLook();
  refresh.join(here.look);
  const first = refresh.now();
  const second = refresh.now();
  expect(second).toBe(first);
  expect(here.calls()).toBe(1);
  here.finish();
  await first;
  const third = refresh.now();
  expect(here.calls()).toBe(2);
  here.finish();
  await third;
});

test("a look that failed doesn't leave the button off", async () => {
  const refresh = refresher();
  refresh.join(() => Promise.reject(new Error("no answer")));
  refresh.join(() => {
    throw new Error("broke before asking");
  });
  await refresh.now();
  expect(refresh.looking()).toBe(false);
});

test("a screen that left is not looked at, and the button hears when a round starts and ends", async () => {
  const refresh = refresher();
  const gone = heldLook();
  const leave = refresh.join(gone.look);
  leave();
  let heard = 0;
  const stop = refresh.subscribe(() => heard++);
  await refresh.now();
  expect(gone.calls()).toBe(0);
  expect(heard).toBe(2);
  stop();
  await refresh.now();
  expect(heard).toBe(2);
});
