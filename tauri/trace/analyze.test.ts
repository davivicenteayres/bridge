import { expect, test } from "bun:test";
import {
  LIMITS,
  animationFrames,
  clickToFrame,
  droppedFrames,
  idleLine,
  judge,
  longTasks,
  parseTraceEvents,
  rendererTasks,
  runLine,
  type IdleNumbers,
  type RunNumbers,
} from "./analyze.ts";

const RENDERER = { pid: 7, tid: 1 };
const COMPOSITOR = { pid: 7, tid: 2 };

const named = [
  { name: "thread_name", ph: "M", ...RENDERER, args: { name: "CrRendererMain" } },
  { name: "thread_name", ph: "M", ...COMPOSITOR, args: { name: "Compositor" } },
];

function task(ms: number, where = RENDERER) {
  return { name: "RunTask", ph: "X", ts: 1, dur: ms * 1000, ...where };
}

function frame(sequence: number, state: string, ph = "b") {
  return {
    name: "PipelineReporter",
    ph,
    ts: sequence,
    pid: 9,
    tid: 3,
    id2: { local: `0x${sequence}` },
    args: { chrome_frame_reporter: { state, frame_sequence: sequence } },
  };
}

const run = (over: Partial<RunNumbers> = {}): RunNumbers => ({
  cpu: 1,
  tasks: 40,
  droppedFrames: 0,
  longTasks: [],
  steps: [{ step: "aba Ponte", ms: 24 }],
  ...over,
});

const still: IdleNumbers = { seconds: 5, tasks: 12, animationFrames: 0, animations: 0 };

test("only the page's main thread counts, and only tasks over 50 ms are long", () => {
  const events = parseTraceEvents([...named, task(12), task(51), task(80, COMPOSITOR), task(120)]);
  expect(rendererTasks(events)).toHaveLength(3);
  expect(longTasks(events)).toEqual([51, 120]);
});

test("a trace event without a name, phase or thread is left out", () => {
  expect(parseTraceEvents([{ ph: "X", pid: 1, tid: 1 }, "x", null, task(1)])).toHaveLength(1);
});

test("a dropped frame counts once, however many times the reporter says it", () => {
  const events = parseTraceEvents([
    frame(1, "STATE_PRESENTED_ALL"),
    frame(2, "STATE_DROPPED"),
    frame(2, "STATE_DROPPED"),
    frame(2, "STATE_DROPPED", "e"),
    frame(3, "STATE_DROPPED"),
  ]);
  expect(droppedFrames(events)).toBe(2);
});

test("without the pipeline reporter, the old DroppedFrame events count", () => {
  const events = parseTraceEvents([
    { name: "DroppedFrame", ph: "I", pid: 9, tid: 3 },
    { name: "DroppedFrame", ph: "I", pid: 9, tid: 3 },
  ]);
  expect(droppedFrames(events)).toBe(2);
});

test("animation frames are counted on the page's main thread only", () => {
  const events = parseTraceEvents([
    ...named,
    { name: "RequestAnimationFrame", ph: "I", ...RENDERER },
    { name: "FireAnimationFrame", ph: "X", ...RENDERER, dur: 10 },
    { name: "FireAnimationFrame", ph: "X", ...COMPOSITOR, dur: 10 },
  ]);
  expect(animationFrames(events)).toBe(2);
});

test("the click reaches the frame in the slowest of its input events, or under the floor", () => {
  expect(
    clickToFrame([
      { name: "pointerdown", duration: 24 },
      { name: "click", duration: 40 },
      { name: "keydown", duration: 200 },
    ]),
  ).toBe(40);
  expect(clickToFrame([])).toBeNull();
});

test("the numbers within the limits pass, and each one over says which and by how much", () => {
  const runs = [run(), run({ cpu: 4 })];
  expect(judge(runs, still)).toEqual([]);
  const problems = judge(
    [
      run({ droppedFrames: 11, longTasks: [70], steps: [{ step: "aba Ponte", ms: 120 }] }),
      run({ cpu: 4 }),
    ],
    { ...still, animationFrames: 3, animations: 1 },
  );
  expect(problems).toEqual([
    "CPU 1×: 11 quadros perdidos, o teto é 10.",
    "CPU 1×: 1 tarefas acima de 50 ms, o teto é 0.",
    "CPU 1×: aba Ponte levou 120 ms do clique ao quadro, o teto é 100 ms.",
    "parada, a página pediu 3 requestAnimationFrame, o teto é 0.",
    "parada, 1 animações seguiam rodando, o teto é 0.",
  ]);
});

test("an empty trace or a missing round never passes", () => {
  expect(judge([run({ tasks: 0 })], { ...still, tasks: 0 })).toEqual([
    "o trace da CPU 1× não trouxe nenhuma tarefa da página.",
    "faltou a volta com a CPU 4×.",
    "o trace da Bridge parada não trouxe nenhuma tarefa da página.",
  ]);
});

test("the idle Bridge has no room for a single animation frame", () => {
  expect(LIMITS.idleAnimationFrames).toBe(0);
  expect(LIMITS.idleAnimations).toBe(0);
  expect(LIMITS.runs.map((limit) => limit.cpu)).toEqual([1, 4]);
});

test("the log lines say each number in words", () => {
  expect(runLine(run({ longTasks: [70, 90], steps: [{ step: "aba Ponte", ms: null }] }))).toBe(
    "CPU 1×: 0 quadros perdidos, tarefas longas: 2 (70, 90 ms); do clique ao quadro: aba Ponte <16 ms.",
  );
  expect(idleLine(still)).toBe("parada por 5 s: 0 requestAnimationFrame e 0 animações rodando.");
});
