import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { choices, preset } from "./fixtures.ts";
import type { PresetsState } from "./presets.ts";
import { restingActions, warmPresetsScreen, type Mount, type WarmTimers } from "./warmScreen.tsx";

function fakeTimers() {
  const idle: (() => void)[] = [];
  const frames: (() => void)[] = [];
  let clock = 1000;
  const timers: WarmTimers = {
    idle: (run) => idle.push(run),
    frame: (run) => frames.push(run),
    now: () => {
      clock += 16.4;
      return clock;
    },
  };
  const runFrame = () => frames.shift()?.();
  return { timers, idle, frames, runFrame };
}

const seen: PresetsState = { state: "seen", presets: [preset()], choices };

test("the hidden Presets screen mounts only when the page is idle, and leaves after two frames", async () => {
  const { timers, idle, runFrame } = fakeTimers();
  const said: string[] = [];
  const mount: Mount = (presets, onMac) => {
    said.push(`montou ${presets.state} ${onMac ? "mac" : "windows"}`);
    return () => said.push("desmontou");
  };
  const warmed = warmPresetsScreen(seen, false, timers, mount);
  expect(said).toEqual([]);
  idle.shift()?.();
  expect(said).toEqual(["montou seen windows"]);
  runFrame();
  expect(said).toEqual(["montou seen windows"]);
  runFrame();
  expect(said).toEqual(["montou seen windows", "desmontou"]);
  expect(await warmed).toEqual({ fromMs: 1016, toMs: 1033 });
});

test("without a list already seen there is nothing to warm, and nothing is mounted", async () => {
  const { timers, idle } = fakeTimers();
  let mounted = false;
  const mount: Mount = () => {
    mounted = true;
    return () => undefined;
  };
  expect(await warmPresetsScreen({ state: "looking" }, false, timers, mount)).toBeNull();
  expect(await warmPresetsScreen({ state: "failed", why: "x" }, false, timers, mount)).toBeNull();
  expect(idle).toEqual([]);
  expect(mounted).toBe(false);
});

test("the warm screen's buttons do nothing: no save, no new preset, no delete", async () => {
  expect(await restingActions.save(preset())).toBeNull();
  expect(await restingActions.remove("x")).toBeNull();
  expect(await restingActions.create()).toBe("aquecimento");
});

test("the warm screen is laid out but never seen: fixed, hidden, without clicks", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const rule = css.slice(css.indexOf(".warm-screen {"));
  const body = rule.slice(0, rule.indexOf("}"));
  for (const line of [
    "position: fixed;",
    "inset: 0;",
    "visibility: hidden;",
    "pointer-events: none;",
  ])
    expect(body).toContain(line);
  expect(body).not.toContain("display: none");
});
