import { expect, test } from "bun:test";
import { closeWhenOutside } from "./outside.ts";

test("an open menu closes on a click outside it or on Esc, without needing focus, and stops listening once closed", () => {
  const page = new EventTarget();
  let closed = 0;
  let clickInside = false;
  const stop = closeWhenOutside(
    page,
    () => clickInside,
    () => {
      closed += 1;
    },
  );
  clickInside = true;
  page.dispatchEvent(new Event("pointerdown"));
  expect(closed).toBe(0);
  clickInside = false;
  page.dispatchEvent(new Event("pointerdown"));
  expect(closed).toBe(1);
  page.dispatchEvent(Object.assign(new Event("keydown"), { key: "Enter" }));
  expect(closed).toBe(1);
  page.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" }));
  expect(closed).toBe(2);
  stop();
  page.dispatchEvent(new Event("pointerdown"));
  page.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" }));
  expect(closed).toBe(2);
});
