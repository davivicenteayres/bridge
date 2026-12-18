import { expect, test } from "bun:test";
import { answerKey, changeWatcher, failedKey } from "./changes.ts";

test("the same answer again is not a change, so the screen does not redraw", () => {
  const changed = changeWatcher();
  const live = { link: "live", seen: null, background: [{ id: "a-1" }] };
  expect(changed(answerKey(live))).toBe(true);
  expect(changed(answerKey({ link: "live", seen: null, background: [{ id: "a-1" }] }))).toBe(false);
  expect(changed(answerKey({ ...live, link: "stale", seen: "há 46 s" }))).toBe(true);
  expect(changed(answerKey({ ...live, link: "stale", seen: "há 51 s" }))).toBe(true);
  expect(changed(answerKey({ ...live, link: "stale", seen: "há 51 s" }))).toBe(false);
});

test("a failure counts once, and an answer after it counts again", () => {
  const changed = changeWatcher();
  expect(changed(failedKey)).toBe(true);
  expect(changed(failedKey)).toBe(false);
  expect(changed(answerKey(null))).toBe(true);
  expect(answerKey(undefined)).toBe("undefined");
  expect(failedKey).not.toBe(answerKey("failed"));
});
