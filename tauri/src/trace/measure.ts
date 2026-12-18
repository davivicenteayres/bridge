import { invoke } from "@tauri-apps/api/core";

export type StepTime = { step: string; ms: number };

export type TraceReport = {
  steps: StepTime[];
  longTasks: number[];
  frames: number;
  droppedFrames: number;
  idleSeconds: number;
  idleAnimationFrames: number;
  idleAnimations: number;
};

type Step = { step: string; target: () => HTMLElement | null; done: () => boolean };

export const FRAME_GAP_MS = 25;
export const IDLE_SECONDS = 5;

export function droppedFrames(gaps: number[], over = FRAME_GAP_MS): number {
  return gaps.filter((gap) => gap > over).length;
}

export function frameGaps(stamps: number[]): number[] {
  return stamps.slice(1).map((stamp, index) => stamp - (stamps[index] ?? stamp));
}

function usable(each: Element): each is HTMLElement {
  return each instanceof HTMLElement && !(each instanceof HTMLButtonElement && each.disabled);
}

function byText(scope: ParentNode | null, selector: string, texts: string[]): HTMLElement | null {
  const found = [...(scope?.querySelectorAll(selector) ?? [])].find(
    (each) => texts.includes(each.textContent.trim()) && usable(each),
  );
  return found instanceof HTMLElement ? found : null;
}

const openDialog = () => document.querySelector("dialog[open]");

function tab(title: string): Step {
  const target = () => byText(document, "[role=tab]", [title]);
  return {
    step: `aba ${title}`,
    target,
    done: () => target()?.getAttribute("aria-selected") === "true",
  };
}

const ROUTE: Step[] = [
  tab("Ponte"),
  tab("Agentes"),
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
];

function ready(): boolean {
  const selected = document.querySelector("[role=tab][aria-selected=true]");
  return (
    selected?.textContent.trim() === "Agentes" && document.querySelector(".session-row") !== null
  );
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function nextFrame(): Promise<number> {
  return new Promise((resolve) => requestAnimationFrame(resolve));
}

async function waitFor(done: () => boolean, what: string, seconds: number): Promise<void> {
  const deadline = performance.now() + seconds * 1000;
  while (performance.now() < deadline) {
    if (done()) return;
    await sleep(50);
  }
  throw new Error(`${what}: a tela não chegou lá em ${seconds} s.`);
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
    for (const each of ROUTE) {
      const target = each.target();
      if (!target) throw new Error(`${each.step}: não achei o botão na tela.`);
      const clicked = performance.now();
      target.click();
      await nextFrame();
      const painted = await nextFrame();
      await waitFor(each.done, each.step, 5);
      steps.push({ step: each.step, ms: Math.max(0, Math.round(painted - clicked)) });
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
): TraceReport {
  return {
    steps,
    longTasks: longTasks.map((ms) => Math.round(ms)),
    frames: stamps.length,
    droppedFrames: droppedFrames(frameGaps(stamps)),
    idleSeconds: IDLE_SECONDS,
    idleAnimationFrames: still.frames,
    idleAnimations: still.animations,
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
    await waitFor(ready, "a demonstração na aba Agentes, com sessões", 30);
    const { steps, stamps } = await route();
    const still = await idle();
    await invoke("trace_report", { report: buildReport(steps, stamps, longTasks, still) });
  } finally {
    watcher.disconnect();
  }
}
