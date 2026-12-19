import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { firstTheme } from "./firstTheme.ts";

test("the first theme is the data-theme mark the first paint left on the page", () => {
  const marked = { dataset: { theme: "channels-dark" } };
  const plain = { dataset: {} };
  expect(firstTheme(marked)).toBe("channels-dark");
  expect(firstTheme(plain)).toBeNull();
});

test("the page says its first theme before anything else runs", () => {
  const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
  const body = main.split("\n").filter((line) => line !== "" && !line.startsWith("import "));
  expect(body[0]).toBe("sayFirstTheme(firstTheme(document.documentElement));");
});
