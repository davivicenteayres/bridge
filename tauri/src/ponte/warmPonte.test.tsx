import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import type { WarmTimers } from "../presets/warmScreen.tsx";
import { restingMode, warmPonte, warmPonteScreen } from "./warmPonte.tsx";

test("a Ponte aquecida é a aba verdadeira: a roda, um computador ligado, um por juntar e os dois cartões", () => {
  const page = renderToStaticMarkup(warmPonte());
  expect(page).toContain('class="hub-here"');
  expect(page.match(/class="spoke at-/g)?.length).toBeGreaterThanOrEqual(3);
  expect(page).toContain("spoke-join");
  expect(page.match(/class="token"/g)).toHaveLength(2);
  expect(page).not.toContain("<dialog");
});

test("monta só quando a página está parada, e sai depois de dois quadros", async () => {
  const idle: (() => void)[] = [];
  const frames: (() => void)[] = [];
  const said: string[] = [];
  let clock = 0;
  const timers: WarmTimers = {
    idle: (run) => idle.push(run),
    frame: (run) => frames.push(run),
    now: () => (clock += 10),
  };
  const warmed = warmPonteScreen(timers, (committed) => {
    said.push("montou");
    committed();
    return () => said.push("saiu");
  });
  expect(said).toEqual([]);
  idle.shift()?.();
  expect(said).toEqual(["montou"]);
  frames.shift()?.();
  expect(said).toEqual(["montou"]);
  frames.shift()?.();
  expect(said).toEqual(["montou", "saiu"]);
  expect(await warmed).toEqual({ fromMs: 10, commitMs: 20, toMs: 30 });
});

test("não fala com o núcleo, e os botões dela não fazem nada", () => {
  const source = readFileSync(new URL("./warmPonte.tsx", import.meta.url), "utf8");
  for (const word of ["invoke", "LiveBridgeTab", "useWindowsMode", "useMacMoves", "DemoHub"])
    expect(source).not.toContain(word);
  expect(restingMode.onConfirm()).toBeUndefined();
  expect(restingMode.onWake()).toBeUndefined();
});
