import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { WindowButtons } from "./WindowButtons.tsx";
import {
  drawsOwnFrame,
  oncePerFrame,
  snapHovering,
  snapHub,
  windowTexts,
  type WindowSource,
} from "./windowFrame.ts";

const still: WindowSource = {
  act: async () => false,
  maximized: async () => false,
  watchSnap: () => () => {},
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
    /:root\[data-frame="own"\] \.top > \.tabs,\s*:root\[data-frame="own"\] \.top > \.refresh,\s*\.window-buttons,/,
  );
});

test("the buttons call the app, never the page's window API", () => {
  const source = readFileSync(new URL("./windowFrame.ts", import.meta.url), "utf8");
  expect(source).toContain('invoke("window_action", { word })');
  expect(source).not.toContain("@tauri-apps/api/window");
});

test("resizing reads the window at most once per frame", () => {
  const frames: Array<() => void> = [];
  let reads = 0;
  const onResize = oncePerFrame(
    () => {
      reads += 1;
    },
    (step) => frames.push(step),
  );
  for (let i = 0; i < 30; i++) onResize();
  expect(frames.length).toBe(1);
  expect(reads).toBe(0);
  frames.shift()?.();
  expect(reads).toBe(1);
  onResize();
  onResize();
  expect(frames.length).toBe(1);
  frames.shift()?.();
  expect(reads).toBe(2);
});

test("a cover or a sheet over the tabs row does not drag the window", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(css).toMatch(
    /:root\[data-frame="own"\] \.over,\s*:root\[data-frame="own"\] dialog \{[^}]*app-region: no-drag;/,
  );
});

test("resizing goes through the once-per-frame gate", () => {
  const source = readFileSync(new URL("./WindowButtons.tsx", import.meta.url), "utf8");
  expect(source).toContain("const onResize = oncePerFrame(read);");
  expect(source).toContain('window.addEventListener("resize", onResize);');
});

test("over the maximize button, the app's native cover says when the mouse comes and goes, and the button lights up as with :hover", () => {
  expect(snapHovering("entrar")).toBe(true);
  expect(snapHovering("sair")).toBe(false);
  expect(snapHovering("apertar")).toBeNull();
  expect(snapHovering(true)).toBeNull();
  const source = readFileSync(new URL("./windowFrame.ts", import.meta.url), "utf8");
  expect(source).toContain('invoke("window_snap_watch", { onEvent })');
  const buttons = readFileSync(new URL("./WindowButtons.tsx", import.meta.url), "utf8");
  expect(buttons).toContain('className={snapHover ? "hover" : undefined}');
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(css).toContain(".window-buttons button:hover,\n.window-buttons button.hover {");
  expect(renderToStaticMarkup(<WindowButtons source={still} />)).not.toContain('class="hover"');
});

test("the bar and the sheet's copy of the buttons share one watch on the app, and a copy that opens under the pointer starts lit", () => {
  const heard: ((word: unknown) => void)[] = [];
  const watch = snapHub((onWord) => {
    heard.push(onWord);
  });
  const tell = (word: unknown) => heard[0]?.(word);
  const bar: boolean[] = [];
  const sheet: boolean[] = [];
  const stopBar = watch((now) => bar.push(now));
  const stopSheet = watch((now) => sheet.push(now));
  expect(heard.length).toBe(1);
  tell("entrar");
  expect(bar).toEqual([true]);
  expect(sheet).toEqual([true]);
  stopSheet();
  tell("sair");
  tell("apertar");
  expect(bar).toEqual([true, false]);
  expect(sheet).toEqual([true]);
  tell("entrar");
  const late: boolean[] = [];
  watch((now) => late.push(now));
  expect(late).toEqual([true]);
  expect(heard.length).toBe(1);
  stopBar();
});
