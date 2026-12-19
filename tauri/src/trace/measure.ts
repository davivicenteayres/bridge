import { invoke } from "@tauri-apps/api/core";

export type StepTime = { step: string; ms: number; settledMs: number; droppedFrames: number };

export type TraceReport = {
  steps: StepTime[];
  longTasks: number[];
  frames: number;
  droppedFrames: number;
  idleSeconds: number;
  idleAnimationFrames: number;
  idleAnimations: number;
  reducedMotion: boolean;
  windowGlass: WindowGlass;
};

export type WindowGlass = "mica" | "acrylic" | "nenhum";

export function windowGlassOf(marked: string | undefined): WindowGlass {
  return marked === "mica" || marked === "acrylic" ? marked : "nenhum";
}

type Step = { step: string; target: () => HTMLElement | null; done: () => boolean };

export type FrameCheck = { shown: boolean; at: number };

export type TraceStop = { at: "ready" } | { at: "step"; index: number } | { at: "report" };

export const FRAME_GAP_MS = 25;
export const IDLE_SECONDS = 5;
export const STEP_SECONDS = 5;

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

const ROUTE: Step[] = [
  tab("bridge", "Ponte"),
  tab("requests", "Pedidos"),
  tab("agents", "Agentes"),
  {
    step: "abrir a folha Nova sessão",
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
  tab(
    "agents",
    "Agentes",
    "voltar à aba Agentes",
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

async function untilShown(shown: () => boolean, clicked: number): Promise<number | null> {
  const checks: FrameCheck[] = [];
  while (performance.now() - clicked < STEP_SECONDS * 1000) {
    const check = await frameCheck(shown);
    checks.push(check);
    if (check.shown) break;
  }
  return clickToFrame(checks, clicked);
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

class StepFailed extends Error {
  constructor(readonly stop: TraceStop) {
    super(stop.at);
  }
}

async function route(): Promise<{ steps: StepTime[]; stamps: number[] }> {
  const stamps: number[] = [];
  let running = true;
  const loop = (stamp: number) => {
    stamps.push(stamp);
    if (running) requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
  const steps: StepTime[] = [];
  try {
    for (const [index, each] of ROUTE.entries()) {
      const target = each.target();
      if (!target) throw new StepFailed({ at: "step", index });
      const clicked = performance.now();
      target.click();
      const ms = await untilShown(each.done, clicked);
      if (ms === null) throw new StepFailed({ at: "step", index });
      const settledMs = await untilSettled(clicked);
      if (settledMs === null) throw new StepFailed({ at: "step", index });
      const dropped = droppedBetween(stamps, clicked, clicked + settledMs);
      steps.push({ step: each.step, ms, settledMs, droppedFrames: dropped });
      await sleep(300);
    }
  } finally {
    running = false;
  }
  return { steps, stamps };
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
  longTasks: number[],
  still: { frames: number; animations: number },
  reducedMotion: boolean,
  windowGlass: WindowGlass,
): TraceReport {
  return {
    steps,
    longTasks: longTasks.map((ms) => Math.round(ms)),
    frames: stamps.length,
    droppedFrames: droppedFrames(frameGaps(stamps)),
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: still.frames,
    idleAnimations: still.animations,
    reducedMotion,
    windowGlass,
  };
}

export async function traceIfAsked(): Promise<void> {
  const wanted: unknown = await invoke("trace_wanted").catch(() => false);
  if (wanted !== true) return;
  const longTasks: number[] = [];
  const watcher = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) longTasks.push(entry.duration);
  });
  watcher.observe({ type: "longtask" });
  try {
    if (!(await waitFor(ready, 30))) throw new StepFailed({ at: "ready" });
    const { steps, stamps } = await route();
    const still = await idle();
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    await invoke("trace_report", {
      report: buildReport(
        steps,
        stamps,
        longTasks,
        still,
        reduced,
        windowGlassOf(document.documentElement.dataset["glass"]),
      ),
    });
  } catch (error) {
    const stop: TraceStop = error instanceof StepFailed ? error.stop : { at: "report" };
    await invoke("trace_failed", { stop }).catch(() => false);
  } finally {
    watcher.disconnect();
  }
}
