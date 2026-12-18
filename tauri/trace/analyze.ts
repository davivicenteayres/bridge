export type TraceEvent = {
  name: string;
  ph: string;
  ts: number;
  dur: number | null;
  pid: number;
  tid: number;
  id: string | null;
  args: Record<string, unknown>;
};

export type StepTime = { step: string; ms: number | null };

export type RunNumbers = {
  cpu: number;
  tasks: number;
  droppedFrames: number;
  longTasks: number[];
  steps: StepTime[];
};

export type IdleNumbers = {
  seconds: number;
  tasks: number;
  animationFrames: number;
  animations: number;
};

export type RunLimits = {
  cpu: number;
  droppedFrames: number;
  longTasks: number;
  clickToFrameMs: number;
};

export type Limits = { runs: RunLimits[]; idleAnimationFrames: number; idleAnimations: number };

export const LONG_TASK_MS = 50;
export const EVENT_TIMING_FLOOR_MS = 16;

export const LIMITS: Limits = {
  runs: [
    { cpu: 1, droppedFrames: 10, longTasks: 0, clickToFrameMs: 100 },
    { cpu: 4, droppedFrames: 30, longTasks: 3, clickToFrameMs: 250 },
  ],
  idleAnimationFrames: 0,
  idleAnimations: 0,
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function idOf(value: Record<string, unknown>): string | null {
  const id = value["id"] ?? value["id2"];
  if (typeof id === "string" || typeof id === "number") return String(id);
  if (isRecord(id)) {
    const local = id["local"] ?? id["global"];
    if (typeof local === "string" || typeof local === "number") return String(local);
  }
  return null;
}

export function parseTraceEvent(value: unknown): TraceEvent | null {
  if (!isRecord(value)) return null;
  const { name, ph, ts, dur, pid, tid, args } = value;
  if (typeof name !== "string" || typeof ph !== "string") return null;
  if (typeof pid !== "number" || typeof tid !== "number") return null;
  return {
    name,
    ph,
    ts: typeof ts === "number" ? ts : 0,
    dur: typeof dur === "number" ? dur : null,
    pid,
    tid,
    id: idOf(value),
    args: isRecord(args) ? args : {},
  };
}

export function parseTraceEvents(values: unknown[]): TraceEvent[] {
  return values.map(parseTraceEvent).filter((event) => event !== null);
}

function threadKey(event: TraceEvent): string {
  return `${event.pid}:${event.tid}`;
}

export function rendererThreads(events: TraceEvent[]): Set<string> {
  const threads = new Set<string>();
  for (const event of events) {
    if (event.ph === "M" && event.name === "thread_name" && event.args["name"] === "CrRendererMain")
      threads.add(threadKey(event));
  }
  return threads;
}

function inRenderer(events: TraceEvent[]): TraceEvent[] {
  const threads = rendererThreads(events);
  return events.filter((event) => threads.has(threadKey(event)));
}

export function rendererTasks(events: TraceEvent[]): TraceEvent[] {
  return inRenderer(events).filter((event) => event.name === "RunTask" && event.ph === "X");
}

export function longTasks(events: TraceEvent[], overMs = LONG_TASK_MS): number[] {
  return rendererTasks(events)
    .map((event) => (event.dur ?? 0) / 1000)
    .filter((ms) => ms > overMs)
    .map((ms) => Math.round(ms));
}

function frameState(event: TraceEvent): string | null {
  const reporter = event.args["chrome_frame_reporter"];
  if (!isRecord(reporter)) return null;
  const state = reporter["state"];
  return typeof state === "string" ? state : null;
}

function frameSequence(event: TraceEvent): string {
  const reporter = event.args["chrome_frame_reporter"];
  const sequence = isRecord(reporter) ? reporter["frame_sequence"] : undefined;
  return typeof sequence === "number" || typeof sequence === "string"
    ? `${event.pid}:${sequence}`
    : `${event.pid}:${event.id ?? event.ts}`;
}

export function droppedFrames(events: TraceEvent[]): number {
  const reporters = events.filter((event) => event.name === "PipelineReporter" && event.ph !== "e");
  if (reporters.length > 0) {
    const dropped = new Set<string>();
    for (const event of reporters) {
      if (frameState(event) === "STATE_DROPPED") dropped.add(frameSequence(event));
    }
    return dropped.size;
  }
  return events.filter((event) => event.name === "DroppedFrame").length;
}

export function animationFrames(events: TraceEvent[]): number {
  return inRenderer(events).filter(
    (event) => event.name === "FireAnimationFrame" || event.name === "RequestAnimationFrame",
  ).length;
}

export type EventTiming = { name: string; duration: number };

const INPUT_EVENTS = new Set(["pointerdown", "pointerup", "mousedown", "mouseup", "click"]);

export function clickToFrame(timings: EventTiming[]): number | null {
  const durations = timings
    .filter((timing) => INPUT_EVENTS.has(timing.name))
    .map((timing) => timing.duration);
  return durations.length === 0 ? null : Math.max(...durations);
}

function stepWords(step: StepTime): string {
  return step.ms === null
    ? `${step.step} <${EVENT_TIMING_FLOOR_MS} ms`
    : `${step.step} ${step.ms} ms`;
}

export function runLine(run: RunNumbers): string {
  const long =
    run.longTasks.length === 0
      ? "nenhuma"
      : `${run.longTasks.length} (${run.longTasks.join(", ")} ms)`;
  return `CPU ${run.cpu}×: ${run.droppedFrames} quadros perdidos, tarefas longas: ${long}; do clique ao quadro: ${run.steps.map(stepWords).join(" · ")}.`;
}

export function idleLine(idle: IdleNumbers): string {
  return `parada por ${idle.seconds} s: ${idle.animationFrames} requestAnimationFrame e ${idle.animations} animações rodando.`;
}

export function judge(runs: RunNumbers[], idle: IdleNumbers, limits: Limits = LIMITS): string[] {
  const problems: string[] = [];
  for (const limit of limits.runs) {
    const run = runs.find((each) => each.cpu === limit.cpu);
    if (!run) {
      problems.push(`faltou a volta com a CPU ${limit.cpu}×.`);
      continue;
    }
    if (run.tasks === 0)
      problems.push(`o trace da CPU ${run.cpu}× não trouxe nenhuma tarefa da página.`);
    if (run.droppedFrames > limit.droppedFrames)
      problems.push(
        `CPU ${run.cpu}×: ${run.droppedFrames} quadros perdidos, o teto é ${limit.droppedFrames}.`,
      );
    if (run.longTasks.length > limit.longTasks)
      problems.push(
        `CPU ${run.cpu}×: ${run.longTasks.length} tarefas acima de ${LONG_TASK_MS} ms, o teto é ${limit.longTasks}.`,
      );
    for (const step of run.steps) {
      if (step.ms !== null && step.ms > limit.clickToFrameMs)
        problems.push(
          `CPU ${run.cpu}×: ${step.step} levou ${step.ms} ms do clique ao quadro, o teto é ${limit.clickToFrameMs} ms.`,
        );
    }
  }
  if (idle.tasks === 0)
    problems.push("o trace da Bridge parada não trouxe nenhuma tarefa da página.");
  if (idle.animationFrames > limits.idleAnimationFrames)
    problems.push(
      `parada, a página pediu ${idle.animationFrames} requestAnimationFrame, o teto é ${limits.idleAnimationFrames}.`,
    );
  if (idle.animations > limits.idleAnimations)
    problems.push(
      `parada, ${idle.animations} animações seguiam rodando, o teto é ${limits.idleAnimations}.`,
    );
  return problems;
}
