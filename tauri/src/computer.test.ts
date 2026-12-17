import { expect, test } from "bun:test";
import { computerName, parseComputer } from "./computer.ts";

test("only the two computers the core knows are accepted", () => {
  expect(parseComputer("mac")).toBe("mac");
  expect(parseComputer("windows")).toBe("windows");
  for (const other of ["Windows", "linux", "", 1, null, undefined, { computer: "mac" }]) {
    expect(parseComputer(other)).toBeNull();
  }
});

test("the name is the one the person reads", () => {
  expect(computerName("mac")).toBe("Mac");
  expect(computerName("windows")).toBe("Windows");
});
