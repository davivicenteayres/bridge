import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
  IDLE_SECONDS,
  ROUTE_STEPS,
  buildReport,
  clickToFrame,
  droppedBetween,
  droppedFrames,
  frameGaps,
  named,
  settled,
  windowGlassOf,
} from "./measure.ts";

test("the gaps between frames come from their stamps, and only a gap over 25 ms is a dropped frame", () => {
  const gaps = frameGaps([0, 16, 33, 80, 96]);
  expect(gaps).toEqual([16, 17, 47, 16]);
  expect(droppedFrames(gaps)).toBe(1);
  expect(droppedFrames([])).toBe(0);
});

test("the report carries numbers only, rounded, with the idle count apart", () => {
  const report = buildReport(
    [{ step: "aba Ponte", ms: 24, settledMs: 300, droppedFrames: 0 }],
    [0, 16, 60],
    [51.6, 80.2],
    {
      frames: 0,
      animations: 0,
    },
    false,
    "nenhum",
  );
  expect(report).toEqual({
    steps: [{ step: "aba Ponte", ms: 24, settledMs: 300, droppedFrames: 0 }],
    longTasks: [52, 80],
    frames: 3,
    droppedFrames: 1,
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: 0,
    idleAnimations: 0,
    reducedMotion: false,
    windowGlass: "nenhum",
  });
});

test("click to frame counts the first frame that shows the change, timed after its paint", () => {
  const checks = [
    { shown: false, at: 116 },
    { shown: false, at: 133 },
    { shown: true, at: 150 },
    { shown: true, at: 166 },
  ];
  expect(clickToFrame(checks, 100)).toBe(50);
  expect(clickToFrame(checks.slice(0, 2), 100)).toBeNull();
  expect(clickToFrame([], 100)).toBeNull();
  expect(clickToFrame([{ shown: true, at: 99.6 }], 100)).toBe(0);
});

test("the page walks the same route the core accepts, through Presets and back to Agents", () => {
  const core = readFileSync(new URL("../../core/src/trace.rs", import.meta.url), "utf8");
  const block = core.slice(
    core.indexOf("pub const ROUTE"),
    core.indexOf("];", core.indexOf("pub const ROUTE")),
  );
  const names = [...block.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  expect(names).toEqual([...ROUTE_STEPS]);
  expect(ROUTE_STEPS.slice(-3)).toEqual([
    "aba Presets",
    "escolher outro preset",
    "voltar à aba Agentes",
  ]);
});

test("a step settles only when no animation is still running", () => {
  expect(settled([])).toBe(true);
  expect(settled([{ playState: "finished" }, { playState: "idle" }])).toBe(true);
  expect(settled([{ playState: "finished" }, { playState: "running" }])).toBe(false);
});

test("a step counts only the frames dropped between its click and the end of its animation", () => {
  const stamps = [0, 16, 32, 80, 96, 112, 200, 216];
  expect(droppedBetween(stamps, 10, 120)).toBe(1);
  expect(droppedBetween(stamps, 90, 220)).toBe(1);
  expect(droppedBetween(stamps, 0, 40)).toBe(0);
});

test("the window glass comes from the mark on the page root, and no mark is Nenhum", () => {
  expect(windowGlassOf(undefined)).toBe("nenhum");
  expect(windowGlassOf("mica")).toBe("mica");
  expect(windowGlassOf("acrylic")).toBe("acrylic");
  expect(windowGlassOf("C:\\Users")).toBe("nenhum");
});

function button(text: string, label: string | null) {
  return {
    textContent: text,
    getAttribute: (name: string) => (name === "aria-label" ? label : null),
  };
}

test("the trace finds a button by its text or, when it shows only an icon, by the start of its aria-label", () => {
  const names = ["Parar", "Tirar da lista"];
  expect(named(button("", "Parar a sessão side-project-b1"), names)).toBe(true);
  expect(named(button("", "Tirar da lista a sessão web-server-rev"), names)).toBe(true);
  expect(named(button("Cancelar", null), ["Cancelar"])).toBe(true);
  expect(named(button("", "Retomar a sessão x"), names)).toBe(false);
  expect(named(button("", "Parar tudo"), ["Parar a"])).toBe(false);
});
