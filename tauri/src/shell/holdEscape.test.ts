import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { holdEscape } from "./holdEscape.ts";

const read = (name: string) => readFileSync(new URL(name, import.meta.url), "utf8");

function press(page: EventTarget, key: string): boolean {
  const event = Object.assign(new Event("keydown", { cancelable: true }), { key });
  page.dispatchEvent(event);
  return event.defaultPrevented;
}

test("while a request waits, Escape never closes it, wherever the focus is, and the other keys still work (T21912)", () => {
  const page = new EventTarget();
  expect(press(page, "Escape")).toBe(false);
  const release = holdEscape(page);
  expect([press(page, "Escape"), press(page, "Escape"), press(page, "Escape")]).toEqual([
    true,
    true,
    true,
  ]);
  expect(press(page, "Enter")).toBe(false);
  expect(press(page, "Tab")).toBe(false);
  release();
  expect(press(page, "Escape")).toBe(false);
});

test("the card over everything holds Escape in the whole page, and opens and closes without the spring, whose copy would jump to the corner (T21912)", () => {
  expect(read("./Cover.tsx")).toContain('<Modal className="over" stays');
  const modal = read("./Modal.tsx");
  expect(modal).toContain("const release = stays ? holdEscape(document) : () => undefined;");
  expect(modal).toContain("if (!stays) enterSheet(shown);");
  expect(modal).toContain("if (shown && !stays) leaveSheet(shown);");
});
