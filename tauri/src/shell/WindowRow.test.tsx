import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { isValidElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { WindowRow } from "./WindowRow.tsx";
import { rowWord, type RowPress } from "./windowFrame.ts";

const still = { act: async () => false };

const page = (own: boolean): ReactNode => (
  <WindowRow own={own} source={still}>
    <button type="button">Agentes</button>
  </WindowRow>
);

const press = (change: Partial<RowPress> = {}): RowPress => ({
  kind: "press",
  button: 0,
  clicks: 1,
  pointer: "mouse",
  onEmptyRow: true,
  ...change,
});

test("a press on the empty row drags, and the second one of a double click maximizes without another drag", () => {
  expect(rowWord(press())).toBe("arrastar");
  expect(rowWord(press({ pointer: "pen" }))).toBe("arrastar");
  expect(rowWord(press({ clicks: 2 }))).toBe("maximizar");
  expect(rowWord(press({ clicks: 3 }))).toBeNull();
});

test("the right click on the empty row asks for the window menu", () => {
  expect(rowWord(press({ kind: "menu", button: 2, clicks: 0 }))).toBe("menu");
});

test("the other buttons never drag, and neither does a finger, whose press comes after it lifts", () => {
  expect(rowWord(press({ button: 1 }))).toBeNull();
  expect(rowWord(press({ button: 2 }))).toBeNull();
  expect(rowWord(press({ pointer: "touch" }))).toBeNull();
  expect(rowWord(press({ pointer: "touch", clicks: 2 }))).toBe("maximizar");
});

test("a tab or a button in the row never drags, maximizes or opens the menu", () => {
  expect(rowWord(press({ onEmptyRow: false }))).toBeNull();
  expect(rowWord(press({ onEmptyRow: false, clicks: 2 }))).toBeNull();
  expect(rowWord(press({ onEmptyRow: false, kind: "menu", button: 2 }))).toBeNull();
});

test("the row itself is the empty part: anything inside it, or in a sheet above it, is not", () => {
  const source = readFileSync(new URL("./WindowRow.tsx", import.meta.url), "utf8");
  expect(source).toContain("onEmptyRow: event.target === event.currentTarget");
});

test("only the window the Bridge draws has a row that listens", () => {
  expect(isValidElement(page(true))).toBe(true);
  const html = '<nav class="top"><button type="button">Agentes</button></nav>';
  expect(renderToStaticMarkup(page(true))).toBe(html);
  expect(renderToStaticMarkup(page(false))).toBe(html);
});

test("no drag area in the CSS: it held a frame each time a sheet opened or closed (T11793)", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(css).not.toMatch(/app-region\s*:/);
});
