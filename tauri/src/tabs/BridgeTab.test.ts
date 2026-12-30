import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

function rule(css: string, selector: string): string {
  const start = css.indexOf(`\n${selector} {`);
  expect(start).toBeGreaterThanOrEqual(0);
  return css.slice(start, css.indexOf("}", start));
}

test("the agents start at the top of both cards, like the Mac Bridge", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const tokens = rule(css, ".tokens");
  expect(tokens).not.toContain("margin-top: auto");
  expect(tokens).toContain("align-items: flex-start");
  expect(rule(css, ".place")).not.toContain("justify-content");
});

test("text only for screen readers stays inside the scrolling area, so the window has one scrollbar", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(rule(css, ".hidden-text")).toContain("position: absolute");
  expect(rule(css, ".scroll")).toContain("position: relative");
});
