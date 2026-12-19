import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { WindowButtons } from "./WindowButtons.tsx";
import { drawsOwnFrame, windowTexts, type WindowSource } from "./windowFrame.ts";

const still: WindowSource = {
  act: async () => false,
  maximized: async () => false,
};

test("the three window buttons have their own names, in the Tab order of Windows", () => {
  const page = renderToStaticMarkup(<WindowButtons source={still} />);
  const names = [...page.matchAll(/aria-label="([^"]+)"/g)].map((found) => found[1]);
  expect(names).toEqual(["Minimizar a janela", "Maximizar a janela", "Fechar a janela"]);
  expect(page.match(/<button type="button"/g)?.length).toBe(3);
  expect(page).toContain('class="close"');
  expect(windowTexts.restore).toBe("Restaurar a janela");
  expect(page).not.toMatch(/>Fechar</);
});

test("only a page marked by the app draws the buttons", () => {
  expect(drawsOwnFrame({ dataset: { frame: "own" } })).toBe(true);
  expect(drawsOwnFrame({ dataset: {} })).toBe(false);
});

test("the tabs row drags the window, and what can be clicked in it does not", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(css).toMatch(/:root\[data-frame="own"\] \.top \{[^}]*app-region: drag;/);
  expect(css).toMatch(
    /:root\[data-frame="own"\] \.top > \.tabs,\s*:root\[data-frame="own"\] \.top > \.refresh,\s*\.window-buttons \{\s*app-region: no-drag;/,
  );
});

test("the buttons call the app, never the page's window API", () => {
  const source = readFileSync(new URL("./windowFrame.ts", import.meta.url), "utf8");
  expect(source).toContain('invoke("window_action", { word })');
  expect(source).not.toContain("@tauri-apps/api/window");
});
