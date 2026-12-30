import { expect, test } from "bun:test";
import { heardAtHome, holdsNext, keepHome } from "./homeComputer.ts";

const one = "07".repeat(32);
const another = "08".repeat(32);

function storage() {
  const all = new Map<string, string>();
  return {
    getItem: (key: string) => all.get(key) ?? null,
    setItem: (key: string, value: string) => void all.set(key, value),
    removeItem: (key: string) => void all.delete(key),
  };
}

test("who the Mac said it is stays when the home bridge falls", () => {
  const kept = storage();
  keepHome({ link: "live", computer: one }, kept);
  for (const mac of [
    null,
    { link: "notLinked", computer: null },
    { link: "stale", computer: one },
  ] as const) {
    keepHome(mac, kept);
    expect(heardAtHome(mac, kept)).toBe(one);
  }
});

test("each home reading replaces it, also by none", () => {
  const kept = storage();
  keepHome({ link: "live", computer: one }, kept);
  keepHome({ link: "live", computer: another }, kept);
  expect(heardAtHome(null, kept)).toBe(another);
  keepHome({ link: "live", computer: null }, kept);
  expect(heardAtHome(null, kept)).toBeNull();
});

test("what is not an identity is not kept", () => {
  const kept = storage();
  keepHome({ link: "live", computer: "Mac" }, kept);
  expect(heardAtHome(null, kept)).toBeNull();
});

test("a reading that could not ask keeps the last one", () => {
  const kept = storage();
  keepHome({ link: "live", computer: one }, kept);
  keepHome({ link: "live" }, kept);
  expect(heardAtHome({ link: "live" }, kept)).toBe(one);
});

test("the panel waits for what the person is doing, and only then goes home", () => {
  expect(holdsNext(false, true, false)).toBe(true);
  expect(holdsNext(true, false, true)).toBe(true);
  expect(holdsNext(true, false, false)).toBe(false);
  expect(holdsNext(false, false, true)).toBe(false);
});
