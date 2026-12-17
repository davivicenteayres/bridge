import { expect, test } from "bun:test";
import { parseShellStatus } from "./status.ts";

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
