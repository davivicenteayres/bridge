import { expect, test } from "bun:test";
import { pageFont, type Width } from "./font.ts";

function widths(known: Record<string, number>): Width {
  return (family) => known[family] ?? known["monospace"] ?? null;
}

test("a width that moves away from the fallback means the font is there", () => {
  expect(pageFont(widths({ monospace: 900, '"Segoe UI Variable Text", monospace': 760 }))).toBe(
    "variable",
  );
});

test("without the Variable, the old Segoe UI is the next one checked", () => {
  expect(pageFont(widths({ monospace: 900, '"Segoe UI", monospace': 780 }))).toBe("classic");
});

test("when nothing moves the width, the page says it is on the system font", () => {
  expect(pageFont(widths({ monospace: 900 }))).toBe("system");
});

test("with no canvas to measure, the page does not claim a font it never saw", () => {
  expect(pageFont(() => null)).toBe("system");
});
