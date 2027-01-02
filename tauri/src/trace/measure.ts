import { invoke } from "@tauri-apps/api/core";
import { motionIsReduced } from "../design/motion.ts";
import type { WarmSpan } from "../presets/warmScreen.tsx";
import { gridID } from "../settings/appearance.ts";

export type StepTime = {
  step: string;
  ms: number;
  scriptMs: number;
  settledMs: number;
  droppedFrames: number;
};

export type SlowFrame = {
  step: string;
  ms: number;
  blockingMs: number;
  beforeRenderMs: number;
  callbacksMs: number;
  layoutPaintMs: number;
};

export type FrameTiming = {
  startTime: number;
  duration: number;
  blockingDuration: number;
  renderStart: number;
  styleAndLayoutStart: number;
  scriptsMs: number;
};

export type StepWindow = { step: string; from: number; to: number };

export type LongTask = { ms: number; startMs: number; step: string | null };

export type TaskEntry = { startTime: number; duration: number };

export type TraceReport = {
  steps: StepTime[];
  slowFrames: SlowFrame[];
  longTasks: LongTask[];
  frames: number;
  droppedFrames: number;
  idleSeconds: number;
  idleAnimationFrames: number;
  idleAnimations: number;
  reducedMotion: boolean;
  windowGlass: WindowGlass;
  warmUps: WarmUps;
};

export type WarmMark = {
  fromMs: number;
  commitMs: number;
  toMs: number;
  step: string | null;
};

export type WarmUps = {
  presets: WarmMark | null;
  sheet: WarmMark | null;
  ponte: WarmMark | null;
  routeFromMs: number;
  routeToMs: number;
  firstFrameMs: number | null;
};

export type WarmSpans = {
  presets: WarmSpan | null;
  sheet: WarmSpan | null;
  ponte: WarmSpan | null;
  firstFrameMs: number | null;
};

export const NO_WARM: WarmSpans = {
  presets: null,
  sheet: null,
  ponte: null,
  firstFrameMs: null,
};

export const WARM_WAIT_MS = 5000;

export function warmedOrNot(
  warmed: Promise<WarmSpans>,
  wait: (ms: number) => Promise<void>,
): Promise<WarmSpans> {
  return Promise.race([warmed, wait(WARM_WAIT_MS).then(() => NO_WARM)]);
}

export function longTask(entry: TaskEntry, windows: StepWindow[]): LongTask {
  const end = entry.startTime + entry.duration;
  const step = windows.find((each) => entry.startTime < each.to && end > each.from);
  return {
    ms: Math.round(entry.duration),
    startMs: Math.round(entry.startTime),
    step: step?.step ?? null,
  };
}

export function warmMark(span: WarmSpan | null, windows: StepWindow[]): WarmMark | null {
  if (span === null) return null;
  const step = windows.find(
    (each) => span.fromMs < Math.round(each.to) && span.toMs > Math.round(each.from),
  );
  return { ...span, step: step?.step ?? null };
}

export function warmUps(spans: WarmSpans, windows: StepWindow[]): WarmUps {
  return {
    presets: warmMark(spans.presets, windows),
    sheet: warmMark(spans.sheet, windows),
    ponte: warmMark(spans.ponte, windows),
    routeFromMs: Math.round(windows[0]?.from ?? 0),
    routeToMs: Math.round(windows.at(-1)?.to ?? 0),
    firstFrameMs: spans.firstFrameMs,
  };
}

export type WindowGlass = "mica" | "acrylic" | "nenhum";

export function windowGlassOf(marked: string | undefined): WindowGlass {
  return marked === "mica" || marked === "acrylic" ? marked : "nenhum";
}

type Step = {
  step: string;
  target: () => HTMLElement | null;
  done: () => boolean;
  turnsMidway?: true;
  byHand?: true;
};

export type FrameCheck = { shown: boolean; at: number };

export type TraceStop =
  | { at: "ready" }
  | { at: "step"; index: number }
  | { at: "report" }
  | { at: "error" };

export const FRAME_GAP_MS = 25;
export const IDLE_SECONDS = 5;
export const STEP_SECONDS = 5;
export const HAND_SECONDS = 15;
export const HAND_RESTS_MS = 300;
export const HAND_PLACES = 20;

function numberIn(entry: PerformanceEntry, key: string): number | null {
  const value: unknown = Reflect.get(entry, key);
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function scriptsMs(entry: PerformanceEntry): number {
  const scripts: unknown = Reflect.get(entry, "scripts");
  if (!Array.isArray(scripts)) return 0;
  return scripts.reduce<number>((total, script: unknown) => {
    if (typeof script !== "object" || script === null) return total;
    const duration: unknown = Reflect.get(script, "duration");
    return typeof duration === "number" && Number.isFinite(duration) ? total + duration : total;
  }, 0);
}

export function frameTiming(entry: PerformanceEntry): FrameTiming | null {
  const blockingDuration = numberIn(entry, "blockingDuration");
  const renderStart = numberIn(entry, "renderStart");
  const styleAndLayoutStart = numberIn(entry, "styleAndLayoutStart");
  if (blockingDuration === null || renderStart === null || styleAndLayoutStart === null)
    return null;
  return {
    startTime: entry.startTime,
    duration: entry.duration,
    blockingDuration,
    renderStart,
    styleAndLayoutStart,
    scriptsMs: scriptsMs(entry),
  };
}

const wholeMs = (value: number) => Math.max(0, Math.round(value));

export async function timeClick(
  click: () => void,
  now: () => number = () => performance.now(),
): Promise<number> {
  const start = now();
  click();
  await Promise.resolve();
  return wholeMs(now() - start);
}

export function slowFrame(frame: FrameTiming, windows: StepWindow[]): SlowFrame | null {
  const end = frame.startTime + frame.duration;
  const step = windows.find((each) => frame.startTime < each.to && end > each.from);
  if (step === undefined) return null;
  const render = frame.renderStart > 0 ? frame.renderStart : end;
  const layout = frame.styleAndLayoutStart > 0 ? frame.styleAndLayoutStart : render;
  const callbacksMs = wholeMs(layout - render);
  const layoutPaintMs = wholeMs(end - layout);
  const blockingMs = wholeMs(frame.blockingDuration);
  if (blockingMs + wholeMs(frame.scriptsMs) + callbacksMs + layoutPaintMs === 0) return null;
  return {
    step: step.step,
    ms: wholeMs(frame.duration),
    blockingMs,
    beforeRenderMs: wholeMs(render - frame.startTime),
    callbacksMs,
    layoutPaintMs,
  };
}

export function clickToFrame(checks: FrameCheck[], clicked: number): number | null {
  const first = checks.find((each) => each.shown);
  return first === undefined ? null : Math.max(0, Math.round(first.at - clicked));
}

export function droppedFrames(gaps: number[], over = FRAME_GAP_MS): number {
  return gaps.filter((gap) => gap > over).length;
}

export function frameGaps(stamps: number[]): number[] {
  return stamps.slice(1).map((stamp, index) => stamp - (stamps[index] ?? stamp));
}

export function droppedBetween(stamps: number[], from: number, to: number): number {
  return droppedFrames(frameGaps(stamps.filter((stamp) => stamp >= from && stamp <= to)));
}

function usable(each: Element): each is HTMLElement {
  return each instanceof HTMLElement && !(each instanceof HTMLButtonElement && each.disabled);
}

type Nameable = { textContent: string | null; getAttribute: (name: string) => string | null };

export function named(each: Nameable, names: string[]): boolean {
  const text = (each.textContent ?? "").trim();
  const label = each.getAttribute("aria-label") ?? "";
  return names.some((name) => text === name || label.startsWith(`${name} `));
}

function byText(scope: ParentNode | null, selector: string, texts: string[]): HTMLElement | null {
  const found = [...(scope?.querySelectorAll(selector) ?? [])].find(
    (each) => named(each, texts) && usable(each),
  );
  return found instanceof HTMLElement ? found : null;
}

const openDialog = () => document.querySelector("dialog[open]");

function tab(id: string, title: string, step = `aba ${title}`, shown = (): boolean => true): Step {
  const target = () => document.querySelector<HTMLElement>(`[role=tab][data-tab="${id}"]`);
  return {
    step,
    target,
    done: () => target()?.getAttribute("aria-selected") === "true" && shown(),
  };
}

const cardName = (card: Element) => card.querySelector("b")?.textContent.trim() ?? "";

function otherPreset(): Step {
  let wanted = "";
  return {
    step: "escolher outro preset",
    target: () => {
      const card = document.querySelector<HTMLElement>('.preset-card[aria-pressed="false"]');
      wanted = card ? cardName(card) : "";
      return wanted === "" ? null : card;
    },
    done: () => {
      const chosen = document.querySelector('.preset-card[aria-pressed="true"]');
      return chosen !== null && cardName(chosen) === wanted;
    },
  };
}

function otherComputer(): Step {
  let wanted: HTMLElement | null = null;
  return {
    step: "abrir um cartão",
    target: () => {
      const spokes = document.querySelectorAll<HTMLElement>(
        '.hub button.spoke[aria-pressed="false"]',
      );
      wanted = [...spokes].find((each) => each.getClientRects().length > 0) ?? null;
      return wanted;
    },
    done: () => wanted?.getAttribute("aria-pressed") === "true",
  };
}

const themeName = (choice: Element) =>
  choice.querySelector(":scope > span:last-of-type")?.textContent ?? "";

function gridInUse(): HTMLElement | null {
  const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  return document.getElementById(gridID(dark ? "dark" : "light"));
}

function otherTheme(): Step {
  let wanted = "";
  return {
    step: "escolher um tema",
    target: () => {
      const choice = gridInUse()?.querySelector<HTMLElement>(
        '.theme-choice[aria-pressed="false"]:not(:disabled)',
      );
      wanted = choice ? themeName(choice) : "";
      return choice && wanted !== "" ? choice : null;
    },
    done: () => {
      const pressed = gridInUse()?.querySelector('.theme-choice[aria-pressed="true"]');
      const painted = document.documentElement.dataset["theme"] !== undefined;
      return painted && pressed instanceof Element && themeName(pressed) === wanted;
    },
  };
}

const ROUTE: Step[] = [
  tab("bridge", "Ponte"),
  otherComputer(),
  {
    step: "arrastar a janela",
    target: () => document.querySelector<HTMLElement>("nav.top"),
    done: () => true,
    byHand: true,
  },
  tab("agents", "Agentes"),
  {
    step: "abrir a folha Novo agente",
    target: () => document.querySelector<HTMLElement>("button.capsule.add:not(:disabled)"),
    done: () => document.querySelector("dialog.sheet-dialog[open]") !== null,
  },
  {
    step: "fechar a folha",
    target: () => byText(openDialog(), "button", ["Cancelar"]),
    done: () => openDialog() === null,
  },
  {
    step: "apertar Parar",
    target: () => byText(document, ".session-buttons button", ["Parar", "Tirar da lista"]),
    done: () => document.querySelector("dialog.ask-dialog[open]:not(.sheet-dialog)") !== null,
  },
  {
    step: "Cancelar",
    target: () => byText(openDialog(), "button", ["Cancelar"]),
    done: () => openDialog() === null,
  },
  tab("presets", "Presets", "aba Presets", () => document.querySelector(".preset-card") !== null),
  otherPreset(),
  tab("settings", "Ajustes", "aba Ajustes", () => document.querySelector(".theme-choice") !== null),
  otherTheme(),
  { ...tab("history", "Histórico", "sair pra aba Histórico"), turnsMidway: true },
  tab(
    "agents",
    "Agentes",
    "virar pra aba Agentes no meio",
    () => document.querySelector(".session-row") !== null,
  ),
];

export const ROUTE_STEPS: readonly string[] = ROUTE.map((each) => each.step);

function ready(): boolean {
  const selected = document.querySelector("[role=tab][aria-selected=true]");
  return (
    selected?.textContent.trim() === "Agentes" && document.querySelector(".session-row") !== null
  );
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function frameCheck(shown: () => boolean): Promise<FrameCheck> {
  return new Promise((resolve) =>
    requestAnimationFrame(() => {
      const inFrame = shown();
      setTimeout(() => resolve({ shown: inFrame, at: performance.now() }), 0);
    }),
  );
}

function press(target: HTMLElement): void {
  const box = target.getBoundingClientRect();
  target.dispatchEvent(
    new PointerEvent("pointerdown", {
      bubbles: true,
      isPrimary: true,
      button: 0,
      clientX: box.left + box.width / 2,
      clientY: box.top + box.height / 2,
    }),
  );
  target.click();
}

async function untilShown(shown: () => boolean, clicked: number): Promise<number | null> {
  const checks: FrameCheck[] = [];
  while (performance.now() - clicked < STEP_SECONDS * 1000) {
    const check = await frameCheck(shown);
    checks.push(check);
    if (check.shown) break;
  }
  return clickToFrame(checks, clicked);
}

export type Place = { at: number; x: number; y: number };

export function dragOf(places: readonly Place[]): { from: number; to: number } | null {
  const moved = places.filter(
    (place, index) =>
      index > 0 && (place.x !== places[index - 1]?.x || place.y !== places[index - 1]?.y),
  );
  const [first] = moved;
  const last = moved.at(-1);
  if (!first || !last || moved.length < HAND_PLACES) return null;
  return { from: first.at, to: last.at };
}

export const handRests = (places: readonly Place[], now: number): boolean => {
  const drag = dragOf(places);
  return drag !== null && now - drag.to >= HAND_RESTS_MS;
};

async function dragged(): Promise<{ from: number; to: number } | null> {
  const places: Place[] = [];
  const asked = performance.now();
  await invoke("trace_hands");
  while (performance.now() - asked < HAND_SECONDS * 1000) {
    await new Promise((next) => requestAnimationFrame(next));
    places.push({ at: performance.now(), x: window.screenX, y: window.screenY });
    if (handRests(places, performance.now())) return dragOf(places);
  }
  return null;
}

export function settled(animations: { playState: string }[]): boolean {
  return animations.every((each) => each.playState !== "running");
}

async function untilSettled(clicked: number): Promise<number | null> {
  const checks: FrameCheck[] = [];
  while (performance.now() - clicked < STEP_SECONDS * 1000) {
    const check = await frameCheck(() => settled(document.getAnimations()));
    checks.push(check);
    if (check.shown) break;
  }
  return clickToFrame(checks, clicked);
}

async function waitFor(done: () => boolean, seconds: number): Promise<boolean> {
  const deadline = performance.now() + seconds * 1000;
  while (performance.now() < deadline) {
    if (done()) return true;
    await sleep(50);
  }
  return false;
}

export type ErrorSource = {
  addEventListener: (
    type: "error" | "unhandledrejection",
    listener: (event: Event) => void,
  ) => void;
  removeEventListener: (
    type: "error" | "unhandledrejection",
    listener: (event: Event) => void,
  ) => void;
};

export function watchErrors(source: ErrorSource): { seen: () => boolean; stop: () => void } {
  let failed = false;
  const onError = (event: Event) => {
    if ("error" in event && event.error !== null && event.error !== undefined) failed = true;
  };
  const onRejection = () => {
    failed = true;
  };
  source.addEventListener("error", onError);
  source.addEventListener("unhandledrejection", onRejection);
  return {
    seen: () => failed,
    stop: () => {
      source.removeEventListener("error", onError);
      source.removeEventListener("unhandledrejection", onRejection);
    },
  };
}

class StepFailed extends Error {
  constructor(readonly stop: TraceStop) {
    super(stop.at);
  }
}

async function route(): Promise<{ steps: StepTime[]; stamps: number[]; windows: StepWindow[] }> {
  const stamps: number[] = [];
  let running = true;
  const loop = (stamp: number) => {
    stamps.push(stamp);
    if (running) requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
  const steps: StepTime[] = [];
  const windows: StepWindow[] = [];
  try {
    for (const [index, each] of ROUTE.entries()) {
      const target = each.target();
      if (!target) throw new StepFailed({ at: "step", index });
      if (each.byHand) {
        const drag = await dragged();
        if (drag === null) throw new StepFailed({ at: "step", index });
        const late = droppedBetween(stamps, drag.from, drag.to);
        steps.push({ step: each.step, ms: 0, scriptMs: 0, settledMs: 0, droppedFrames: late });
        windows.push({ step: each.step, ...drag });
        continue;
      }
      const clicked = performance.now();
      const scriptMs = await timeClick(() => press(target));
      const ms = await untilShown(each.done, clicked);
      if (ms === null) throw new StepFailed({ at: "step", index });
      const settledMs = each.turnsMidway ? ms : await untilSettled(clicked);
      if (settledMs === null) throw new StepFailed({ at: "step", index });
      const dropped = droppedBetween(stamps, clicked, clicked + settledMs);
      steps.push({ step: each.step, ms, scriptMs, settledMs, droppedFrames: dropped });
      windows.push({ step: each.step, from: clicked, to: performance.now() });
      if (!each.turnsMidway) await sleep(300);
    }
  } finally {
    running = false;
  }
  return { steps, stamps, windows };
}

async function idle(): Promise<{ frames: number; animations: number }> {
  await sleep(2000);
  const original = window.requestAnimationFrame.bind(window);
  let frames = 0;
  window.requestAnimationFrame = (callback) => {
    frames += 1;
    return original(callback);
  };
  let animations = 0;
  try {
    for (let second = 0; second < IDLE_SECONDS; second++) {
      const running = document.getAnimations().filter((each) => each.playState === "running");
      animations = Math.max(animations, running.length);
      await sleep(1000);
    }
  } finally {
    window.requestAnimationFrame = original;
  }
  return { frames, animations };
}

export function buildReport(
  steps: StepTime[],
  stamps: number[],
  longTasks: LongTask[],
  still: { frames: number; animations: number },
  reducedMotion: boolean,
  windowGlass: WindowGlass,
  warm: WarmUps,
  slowFrames: SlowFrame[] = [],
): TraceReport {
  return {
    steps,
    slowFrames,
    longTasks,
    frames: stamps.length,
    droppedFrames: droppedFrames(frameGaps(stamps)),
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: still.frames,
    idleAnimations: still.animations,
    reducedMotion,
    windowGlass,
    warmUps: warm,
  };
}

export async function traceIfAsked(
  warmed: Promise<WarmSpans> = Promise.resolve(NO_WARM),
): Promise<void> {
  const wanted: unknown = await invoke("trace_wanted").catch(() => false);
  if (wanted !== true) return;
  const tasks: TaskEntry[] = [];
  const watcher = new PerformanceObserver((list) => {
    for (const entry of list.getEntries())
      tasks.push({ startTime: entry.startTime, duration: entry.duration });
  });
  watcher.observe({ type: "longtask" });
  const frames: FrameTiming[] = [];
  const frameWatcher = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) {
      const timing = frameTiming(entry);
      if (timing) frames.push(timing);
    }
  });
  frameWatcher.observe({ type: "long-animation-frame" });
  const errors = watchErrors(window);
  try {
    if (!(await waitFor(ready, 30))) throw new StepFailed({ at: "ready" });
    const spans = await warmedOrNot(warmed, sleep);
    const { steps, stamps, windows } = await route();
    const still = await idle();
    if (errors.seen()) throw new StepFailed({ at: "error" });
    const slow = frames.map((frame) => slowFrame(frame, windows)).filter((frame) => frame !== null);
    const reduced = motionIsReduced(document.documentElement, (query) => window.matchMedia(query));
    await invoke("trace_report", {
      report: buildReport(
        steps,
        stamps,
        tasks.map((entry) => longTask(entry, windows)),
        still,
        reduced,
        windowGlassOf(document.documentElement.dataset["glass"]),
        warmUps(spans, windows),
        slow,
      ),
    });
  } catch (error) {
    const stop: TraceStop = errors.seen()
      ? { at: "error" }
      : error instanceof StepFailed
        ? error.stop
        : { at: "report" };
    await invoke("trace_failed", { stop }).catch(() => false);
  } finally {
    watcher.disconnect();
    frameWatcher.disconnect();
    errors.stop();
  }
}
