import { expect, test } from "bun:test";
import { hub } from "./hub.ts";
import { giveBack, room } from "./shapes.ts";

test("a painted frame lends its lists to the next one", () => {
  const list = room(1234);
  giveBack([{ kind: "poly", closed: false, points: list }]);
  expect(room(1234)).toBe(list);
  expect(room(1234)).not.toBe(list);
});

test("a frame drawn over used lists is the same frame", () => {
  const fresh = structuredClone(hub(9, 9, false));
  giveBack(hub(14, 14, false));
  expect(hub(9, 9, false)).toEqual(fresh);
});

test("two frames not yet painted never share a list", () => {
  const first = hub(9, 9, false);
  const copy = structuredClone(first);
  hub(14, 14, false);
  expect(first).toEqual(copy);
});

test("only a list that was lent is kept, and only once", () => {
  const own = Array.from({ length: 2468 }, () => 0);
  giveBack([{ kind: "poly", closed: false, points: own }]);
  expect(room(1234)).not.toBe(own);
  const list = room(777);
  const shape = { kind: "poly", closed: false, points: list } as const;
  giveBack([shape, shape]);
  expect(room(777)).toBe(list);
  expect(room(777)).not.toBe(list);
});
