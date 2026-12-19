import { expect, test } from "bun:test";
import {
  LIMITS,
  judge,
  parseGlass,
  parseReport,
  reportFromLog,
  summary,
  type Report,
} from "./analyze.ts";

const good: Report = {
  steps: [
    { step: "aba Ponte", ms: 24, settledMs: 300, droppedFrames: 0 },
    { step: "Cancelar", ms: 31, settledMs: 300, droppedFrames: 0 },
  ],
  longTasks: [],
  frames: 180,
  droppedFrames: 2,
  idleSeconds: 5,
  idleAnimationFrames: 0,
  idleAnimations: 0,
  reducedMotion: false,
  windowGlass: "nenhum",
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
  expect(parseReport({ ...good, reducedMotion: "não" })).toBeNull();
  expect(parseReport({ ...good, windowGlass: "vidro" })).toBeNull();
  expect(parseReport({ ...good, droppedFrames: -1 })).toBeNull();
  expect(
    parseReport({ ...good, steps: [{ step: "x", ms: 1.5, settledMs: 1.5, droppedFrames: 0 }] }),
  ).toBeNull();
  expect(parseReport({ ...good, steps: [{ step: "x", ms: 40 }] })).toBeNull();
  expect(parseReport({ ...good, steps: [{ step: "x", ms: 40, settledMs: 90 }] })).toBeNull();
  expect(
    parseReport({ ...good, steps: [{ step: "x", ms: 40, settledMs: 30, droppedFrames: 0 }] }),
  ).toBeNull();
  expect(parseReport({ ...good, longTasks: ["70"] })).toBeNull();
  expect(parseReport(good)).toEqual(good);
});

test("within the limits passes, and each number over says which and by how much", () => {
  expect(judge(good)).toEqual([]);
  expect(
    judge(
      {
        ...good,
        steps: [{ step: "aba Ponte", ms: 200, settledMs: 640, droppedFrames: 0 }],
        longTasks: [60, 70],
        droppedFrames: 17,
        idleAnimationFrames: 3,
        idleAnimations: 1,
        reducedMotion: true,
        windowGlass: "mica",
      },
      LIMITS,
      { motion: "required", glass: "nenhum" },
    ),
  ).toEqual([
    "aba Ponte levou 200 ms do clique ao quadro, o teto é 50 ms.",
    "aba Ponte levou 640 ms do clique ao fim da animação, o teto é 500 ms.",
    "2 tarefas acima de 50 ms, o teto é 1.",
    "17 quadros perdidos, o teto é 16.",
    "parada, a página pediu 3 requestAnimationFrame, o teto é 0.",
    "o sistema ou o Movimento da Bridge pediu menos movimento, então o trace não mediu as animações, e o -TurnOnMotion devia tê-las ligado.",
    "o trace rodou com o vidro da janela Mica, e o pedido era Nenhum.",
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
    "do clique ao quadro: aba Ponte 24 ms · Cancelar 31 ms.",
    "do clique ao fim da animação: aba Ponte 300 ms · Cancelar 300 ms.",
    "quadros perdidos em cada passo, até o fim da animação: aba Ponte 0 · Cancelar 0.",
    "no roteiro: 180 quadros, 2 com mais de 25 ms de intervalo; tarefas acima de 50 ms: 1 (70 ms).",
    "parada por 5 s: 0 requestAnimationFrame e 0 animações rodando.",
    "as animações rodaram: nem o sistema nem o Movimento da Bridge pediram menos movimento.",
    "vidro da janela: Nenhum, com o desfoque dos cartões em CSS (o caso mais caro).",
  ]);
});

test("less motion fails only where the trace turned the animations on; elsewhere it is only noted", () => {
  const still = { ...good, reducedMotion: true };
  expect(judge(still)).toEqual([]);
  expect(judge(still, LIMITS, { motion: "required", glass: null })).toHaveLength(1);
  expect(summary(still)).toContain(
    "o sistema ou o Movimento da Bridge pediu menos movimento: nenhuma animação rodou.",
  );
});

test("each glass is judged against the glass the script asked for", () => {
  const mica = { ...good, windowGlass: "mica" as const };
  expect(judge(mica, LIMITS, { motion: "required", glass: "mica" })).toEqual([]);
  expect(judge(good, LIMITS, { motion: "required", glass: "acrylic" })).toEqual([
    "o trace rodou com o vidro da janela Nenhum, e o pedido era Acrylic.",
  ]);
  expect(parseGlass("acrylic")).toBe("acrylic");
  expect(parseGlass("vidro")).toBeNull();
  expect(parseGlass(undefined)).toBeNull();
});
