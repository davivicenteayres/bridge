import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
  dragOf,
  HAND_PLACES,
  handRests,
  IDLE_SECONDS,
  ROUTE_STEPS,
  buildReport,
  clickToFrame,
  droppedBetween,
  droppedFrames,
  frameGaps,
  frameTiming,
  named,
  slowFrame,
  timeClick,
  settled,
  windowGlassOf,
  warmMark,
  warmUps,
  warmedOrNot,
  longTask,
  NO_WARM,
  WARM_WAIT_MS,
  watchErrors,
} from "./measure.ts";

test("the gaps between frames come from their stamps, and only a gap over 25 ms is a dropped frame", () => {
  const gaps = frameGaps([0, 16, 33, 80, 96]);
  expect(gaps).toEqual([16, 17, 47, 16]);
  expect(droppedFrames(gaps)).toBe(1);
  expect(droppedFrames([])).toBe(0);
});

test("the report carries numbers only, rounded, with the idle count apart", () => {
  const report = buildReport(
    [{ step: "aba Ponte", ms: 24, scriptMs: 8, settledMs: 300, droppedFrames: 0 }],
    [0, 16, 60],
    [
      { ms: 52, startMs: 900, step: null },
      { ms: 80, startMs: 1600, step: "aba Ponte" },
    ],
    {
      frames: 0,
      animations: 0,
    },
    false,
    "nenhum",
    { presets: null, sheet: null, ponte: null, routeFromMs: 0, routeToMs: 0, firstFrameMs: null },
  );
  expect(report).toEqual({
    steps: [{ step: "aba Ponte", ms: 24, scriptMs: 8, settledMs: 300, droppedFrames: 0 }],
    slowFrames: [],
    longTasks: [
      { ms: 52, startMs: 900, step: null },
      { ms: 80, startMs: 1600, step: "aba Ponte" },
    ],
    frames: 3,
    droppedFrames: 1,
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: 0,
    idleAnimations: 0,
    reducedMotion: false,
    windowGlass: "nenhum",
    warmUps: {
      presets: null,
      sheet: null,
      ponte: null,
      routeFromMs: 0,
      routeToMs: 0,
      firstFrameMs: null,
    },
  });
});

test("a warm-up is marked with the step it overlapped, and the route runs from the first click to the last step", () => {
  const windows = [
    { step: "aba Ponte", from: 1500.4, to: 1810 },
    { step: "aba Ajustes", from: 2110, to: 2480.6 },
  ];
  expect(warmMark({ fromMs: 1200, commitMs: 1220, toMs: 1240 }, windows)).toEqual({
    fromMs: 1200,
    commitMs: 1220,
    toMs: 1240,
    step: null,
  });
  expect(warmMark({ fromMs: 1790, commitMs: 1810, toMs: 1830 }, windows)?.step).toBe("aba Ponte");
  expect(warmMark({ fromMs: 1900, commitMs: 1920, toMs: 1940 }, windows)?.step).toBeNull();
  expect(warmMark(null, windows)).toBeNull();
  expect(warmMark({ fromMs: 1470, commitMs: 1485, toMs: 1500 }, windows)?.step).toBeNull();
  expect(warmMark({ fromMs: 1470, commitMs: 1485, toMs: 1501 }, windows)?.step).toBe("aba Ponte");
  expect(
    warmUps(
      {
        presets: null,
        sheet: { fromMs: 2200, commitMs: 2215, toMs: 2230 },
        ponte: null,
        firstFrameMs: 900,
      },
      windows,
    ),
  ).toEqual({
    presets: null,
    sheet: { fromMs: 2200, commitMs: 2215, toMs: 2230, step: "aba Ajustes" },
    ponte: null,
    routeFromMs: 1500,
    routeToMs: 2481,
    firstFrameMs: 900,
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

test("the page walks the same route the core accepts, through Presets, a theme and back to Agents", () => {
  const core = readFileSync(new URL("../../core/src/trace.rs", import.meta.url), "utf8");
  const block = core.slice(
    core.indexOf("pub const ROUTE"),
    core.indexOf("];", core.indexOf("pub const ROUTE")),
  );
  const names = [...block.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  expect(names).toEqual([...ROUTE_STEPS]);
  expect(ROUTE_STEPS.slice(-6)).toEqual([
    "aba Presets",
    "escolher outro preset",
    "aba Ajustes",
    "escolher um tema",
    "sair pra aba Histórico",
    "virar pra aba Agentes no meio",
  ]);
});

const thrown = (type: string, error?: unknown) =>
  Object.assign(new Event(type), error === undefined ? {} : { error });

test("an error of the page or a promise nobody caught fails the trace, and a resize notice does not", () => {
  for (const [event, failed] of [
    [thrown("error", new Error("quebrou")), true],
    [thrown("unhandledrejection"), true],
    [thrown("error", null), false],
  ] as const) {
    const page = new EventTarget();
    const errors = watchErrors(page);
    expect(errors.seen()).toBe(false);
    page.dispatchEvent(event);
    expect(errors.seen()).toBe(failed);
    errors.stop();
  }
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
  expect(named(button("", "Parar o agente side-project-b1"), names)).toBe(true);
  expect(named(button("", "Tirar da lista o agente web-server-rev"), names)).toBe(true);
  expect(named(button("Cancelar", null), ["Cancelar"])).toBe(true);
  expect(named(button("", "Retomar o agente x"), names)).toBe(false);
  expect(named(button("", "Parar tudo"), ["Parar a"])).toBe(false);
});

test("a slow frame becomes numbers only, split before the render, in the frame callbacks and in style, layout and paint, and lands on its step", () => {
  const windows = [
    { step: "aba Ponte", from: 0, to: 40 },
    { step: "aba Presets", from: 1000, to: 1050 },
  ];
  const frame = {
    startTime: 1002,
    duration: 76.4,
    blockingDuration: 26.2,
    renderStart: 1030,
    styleAndLayoutStart: 1036,
    scriptsMs: 20,
  };
  expect(slowFrame(frame, windows)).toEqual({
    step: "aba Presets",
    ms: 76,
    blockingMs: 26,
    beforeRenderMs: 28,
    callbacksMs: 6,
    layoutPaintMs: 42,
  });
  expect(slowFrame({ ...frame, startTime: 500 }, windows)).toBeNull();
  const noRender = slowFrame({ ...frame, renderStart: 0, styleAndLayoutStart: 0 }, windows);
  expect(noRender?.beforeRenderMs).toBe(76);
  expect(noRender?.layoutPaintMs).toBe(0);
});

test("a frame with no work at all leaves the slow list, where the time goes, but still counts as a dropped frame", () => {
  const windows = [{ step: "abrir a folha Novo agente", from: 1000, to: 1040 }];
  const waiting = {
    startTime: 1031,
    duration: 55,
    blockingDuration: 0,
    renderStart: 1086,
    styleAndLayoutStart: 1086,
    scriptsMs: 0,
  };
  expect(slowFrame(waiting, windows)).toBeNull();
  expect(slowFrame({ ...waiting, renderStart: 0, styleAndLayoutStart: 0 }, windows)).toBeNull();
  expect(slowFrame({ ...waiting, scriptsMs: 3 }, windows)?.ms).toBe(55);
  expect(slowFrame({ ...waiting, blockingDuration: 2 }, windows)?.ms).toBe(55);
  expect(slowFrame({ ...waiting, styleAndLayoutStart: 1080 }, windows)?.layoutPaintMs).toBe(6);
  expect(droppedFrames(frameGaps([1000, 1016, 1031, 1086, 1102]))).toBe(1);
});

test("only an entry with the frame numbers is read, and nothing but numbers comes out of it", () => {
  const entry = Object.assign(Object.create(PerformanceEntry.prototype) as PerformanceEntry, {});
  Object.defineProperties(entry, {
    startTime: { value: 10 },
    duration: { value: 60 },
    blockingDuration: { value: 12 },
    renderStart: { value: 40 },
    styleAndLayoutStart: { value: 45 },
    scripts: {
      value: [
        { sourceURL: "http://tauri.localhost/x.js", duration: 7 },
        { sourceURL: "http://tauri.localhost/y.js", duration: 4.5 },
        { sourceURL: "http://tauri.localhost/z.js" },
      ],
    },
  });
  expect(frameTiming(entry)).toEqual({
    startTime: 10,
    duration: 60,
    blockingDuration: 12,
    renderStart: 40,
    styleAndLayoutStart: 45,
    scriptsMs: 11.5,
  });
  const plain = Object.create(PerformanceEntry.prototype) as PerformanceEntry;
  Object.defineProperties(plain, { startTime: { value: 1 }, duration: { value: 2 } });
  expect(frameTiming(plain)).toBeNull();
});

function busy(ms: number): void {
  const until = performance.now() + ms;
  while (performance.now() < until) {
    continue;
  }
}

test("the script time of a click waits for the work React leaves in a microtask, like a render of 30 ms", async () => {
  const handlerOnly = await timeClick(() => busy(5));
  expect(handlerOnly).toBeGreaterThanOrEqual(5);
  const withRender = await timeClick(() => queueMicrotask(() => busy(30)));
  expect(withRender).toBeGreaterThanOrEqual(30);
});

const waitNoTime = () => Promise.resolve();

test("the route waits for the warm-ups, at most 5 s, and a warm-up that never ends counts as not warmed", async () => {
  const spans = {
    presets: { fromMs: 300, commitMs: 330, toMs: 360 },
    sheet: { fromMs: 360, commitMs: 380, toMs: 400 },
    ponte: { fromMs: 400, commitMs: 420, toMs: 440 },
    firstFrameMs: 250,
  };
  const waited: number[] = [];
  const never = (ms: number) => {
    waited.push(ms);
    return new Promise<void>(() => undefined);
  };
  expect(await warmedOrNot(Promise.resolve(spans), never)).toEqual(spans);
  expect(waited).toEqual([WARM_WAIT_MS]);
  expect(WARM_WAIT_MS).toBe(5000);
  expect(await warmedOrNot(new Promise(() => undefined), waitNoTime)).toEqual(NO_WARM);
});

test("a long task keeps when it started and the step it overlapped, rounded", () => {
  const windows = [
    { step: "aba Ponte", from: 1500, to: 1810 },
    { step: "aba Ajustes", from: 2110, to: 2480 },
  ];
  expect(longTask({ startTime: 912.4, duration: 78.6 }, windows)).toEqual({
    ms: 79,
    startMs: 912,
    step: null,
  });
  expect(longTask({ startTime: 1790, duration: 60 }, windows).step).toBe("aba Ponte");
  expect(longTask({ startTime: 1900, duration: 60 }, windows).step).toBeNull();
  expect(longTask({ startTime: 2060, duration: 60 }, windows).step).toBe("aba Ajustes");
});

test("a drag goes from the first place to the last, and a window that barely moved was not dragged", () => {
  const still = { at: 0, x: 10, y: 10 };
  const moved = Array.from({ length: HAND_PLACES }, (_, n) => ({
    at: 100 + n * 16,
    x: 12 + n,
    y: 10,
  }));
  const last = moved.at(-1)?.at ?? 0;
  const rest = { at: last + 100, x: 11 + HAND_PLACES, y: 10 };
  const places = [still, { ...still, at: 84 }, ...moved, rest];
  expect(dragOf(places)).toEqual({ from: 100, to: last });
  expect(dragOf(places.slice(0, -2))).toBeNull();
  expect(dragOf([still])).toBeNull();
  expect(handRests(places, last + 299)).toBe(false);
  expect(handRests(places, last + 300)).toBe(true);
});

test("o núcleo conhece cada aquecimento que a página mede, ou recusaria o relatório inteiro", () => {
  const core = readFileSync(new URL("../../core/src/trace.rs", import.meta.url), "utf8");
  for (const name of Object.keys(NO_WARM).filter((key) => key !== "firstFrameMs"))
    expect(core).toContain(`pub ${name}: Option<WarmMark>,`);
});
