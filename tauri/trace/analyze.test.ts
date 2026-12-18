import { expect, test } from "bun:test";
import { LIMITS, judge, parseReport, reportFromLog, summary, type Report } from "./analyze.ts";

const good: Report = {
  steps: [
    { step: "aba Ponte", ms: 24, scriptMs: 8 },
    { step: "Cancelar", ms: 31, scriptMs: 10 },
  ],
  slowFrames: [],
  longTasks: [],
  frames: 180,
  droppedFrames: 2,
  idleSeconds: 5,
  idleAnimationFrames: 0,
  idleAnimations: 0,
};

test("the report comes from the last Fluidez line of the log", () => {
  const log = [
    "2026-12-18T05:00:00 INFO App: abriu",
    `2026-12-18T05:00:10 INFO App: Fluidez: ${JSON.stringify({ ...good, frames: 1 })}`,
    `2026-12-18T05:00:20 INFO App: Fluidez: ${JSON.stringify(good)}`,
  ].join("\r\n");
  expect(reportFromLog(log)).toEqual(good);
  expect(reportFromLog("nada aqui")).toBeNull();
  expect(reportFromLog("Fluidez: {quebrado")).toBeNull();
});

test("a report with a missing, negative or fractional number is not read", () => {
  expect(parseReport({ ...good, frames: undefined })).toBeNull();
  expect(parseReport({ ...good, droppedFrames: -1 })).toBeNull();
  expect(parseReport({ ...good, steps: [{ step: "x", ms: 1.5 }] })).toBeNull();
  expect(parseReport({ ...good, longTasks: ["70"] })).toBeNull();
  expect(parseReport(good)).toEqual(good);
});

test("within the limits passes, and each number over says which and by how much", () => {
  expect(judge(good)).toEqual([]);
  expect(
    judge({
      ...good,
      steps: [{ step: "aba Ponte", ms: 200, scriptMs: 66 }],
      longTasks: [60, 70],
      droppedFrames: 17,
      idleAnimationFrames: 3,
      idleAnimations: 1,
    }),
  ).toEqual([
    "aba Ponte levou 200 ms do clique ao quadro, o teto é 50 ms.",
    "2 tarefas acima de 50 ms, o teto é 1.",
    "17 quadros perdidos, o teto é 16.",
    "parada, a página pediu 3 requestAnimationFrame, o teto é 0.",
    "parada, 1 animações seguiam rodando, o teto é 0.",
  ]);
});

test("an empty route never passes", () => {
  expect(judge({ ...good, steps: [], frames: 0 })).toEqual([
    "o roteiro não trouxe nenhum passo ou nenhum quadro.",
  ]);
});

test("the idle Bridge has no room for a single animation frame", () => {
  expect(LIMITS.idleAnimationFrames).toBe(0);
  expect(LIMITS.idleAnimations).toBe(0);
});

test("the summary says each number in words", () => {
  expect(summary({ ...good, longTasks: [70] })).toEqual([
    "do clique ao quadro: aba Ponte 24 ms (script 8) · Cancelar 31 ms (script 10).",
    "no roteiro: 180 quadros, 2 com mais de 25 ms de intervalo; tarefas acima de 50 ms: 1 (70 ms).",
    "quadros acima de 50 ms: nenhum.",
    "parada por 5 s: 0 requestAnimationFrame e 0 animações rodando.",
  ]);
});

test("the slow frames are read whole and said in words, split by where the time went", () => {
  const frame = {
    step: "aba Presets",
    ms: 76,
    blockingMs: 26,
    beforeRenderMs: 28,
    callbacksMs: 6,
    layoutPaintMs: 42,
  };
  const withFrame = { ...good, slowFrames: [frame] };
  expect(parseReport(withFrame)).toEqual(withFrame);
  expect(parseReport({ ...good, slowFrames: [{ ...frame, ms: -1 }] })).toBeNull();
  expect(parseReport({ ...good, slowFrames: undefined })).toBeNull();
  expect(summary(withFrame)).toContain(
    "quadros acima de 50 ms: aba Presets 76 ms (antes da pintura 28, callbacks 6, estilo, layout e pintura 42, bloqueando 26).",
  );
  expect(summary(good)).toContain("quadros acima de 50 ms: nenhum.");
  expect(judge(withFrame)).toEqual([]);
});

test("a step without the script time is not a report", () => {
  expect(parseReport({ ...good, steps: [{ step: "aba Ponte", ms: 24 }] })).toBeNull();
});
