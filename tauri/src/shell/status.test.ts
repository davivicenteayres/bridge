import { expect, test } from "bun:test";
import { parseShellStatus, readStatus } from "./status.ts";

test("the core's answer becomes a status only when it says whether this is the demo", () => {
  expect(parseShellStatus({ demo: true })).toEqual({ demo: true });
  expect(parseShellStatus({ demo: false, more: 1 })).toEqual({ demo: false });
  for (const wrong of [{ demo: "sim" }, {}, [true], null]) {
    expect(parseShellStatus(wrong)).toBeNull();
  }
});

test("without a good answer from the core, the footer never claims to be the demo", async () => {
  expect(await readStatus({ read: async () => ({ demo: true }) })).toEqual({ demo: true });
  expect(await readStatus({ read: async () => "torto" })).toEqual({ demo: false });
  expect(await readStatus({ read: () => Promise.reject(new Error("sem núcleo")) })).toEqual({
    demo: false,
  });
});
