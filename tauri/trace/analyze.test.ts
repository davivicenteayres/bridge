import { expect, test } from "bun:test";
import {
  LIMITS,
  WARM_UP_LIMITS,
  judge,
  parseGlass,
  parseReport,
  reportFromLog,
  springProblems,
  springSummary,
  summary,
  taskPlace,
  warmUpSummary,
  warmLine,
  type Report,
} from "./analyze.ts";

const good: Report = {
  steps: [
    { step: "aba Ponte", ms: 24, scriptMs: 8, settledMs: 300, droppedFrames: 0 },
    { step: "Cancelar", ms: 31, scriptMs: 10, settledMs: 300, droppedFrames: 0 },
  ],
  slowFrames: [],
  longTasks: [],
  frames: 180,
  droppedFrames: 2,
  idleSeconds: 5,
  idleAnimationFrames: 0,
  idleAnimations: 0,
  reducedMotion: false,
  windowGlass: "nenhum",
  warmUps: {
    presets: { fromMs: 1210, commitMs: 1227, toMs: 1245, step: null },
    sheet: { fromMs: 1260, commitMs: 1275, toMs: 1290, step: null },
    ponte: { fromMs: 1300, commitMs: 1315, toMs: 1330, step: null },
    routeFromMs: 1500,
    routeToMs: 9800,
    firstFrameMs: 1100,
  },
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
  expect(parseReport({ ...good, longTasks: [70] })).toBeNull();
  expect(parseReport({ ...good, longTasks: [{ ms: 70, startMs: -1, step: null }] })).toBeNull();
  expect(parseReport({ ...good, longTasks: [{ ms: 70, startMs: 900, step: 3 }] })).toBeNull();
  expect(parseReport(good)).toEqual(good);
});

test("within the limits passes, and each number over says which and by how much", () => {
  expect(judge(good)).toEqual([]);
  expect(
    judge(
      {
        ...good,
        steps: [{ step: "aba Ponte", ms: 200, scriptMs: 66, settledMs: 640, droppedFrames: 0 }],
        longTasks: [
          { ms: 60, startMs: 900, step: null },
          { ms: 70, startMs: 1600, step: "aba Ponte" },
        ],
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
    "2 tarefas acima de 50 ms fora dos aquecimentos, o teto é 1.",
    "17 quadros perdidos, o teto é 16.",
    "parada, a página pediu 3 requestAnimationFrame, o teto é 0.",
    "o sistema ou o Movimento da Bridge pediu menos movimento, então o trace não mediu as animações, e o -TurnOnMotion devia tê-las ligado.",
    "o trace rodou com o vidro da janela Mica, e o pedido era Nenhum.",
    "parada, 1 animações seguiam rodando, o teto é 0.",
  ]);
});

test("the warm-up trace never fails for a time, and still fails for an empty route or the wrong conditions", () => {
  const slow: Report = {
    ...good,
    steps: [{ step: "aba Pedidos", ms: 514, scriptMs: 9, settledMs: 886, droppedFrames: 9 }],
    longTasks: [
      { ms: 460, startMs: 1600, step: "aba Pedidos" },
      { ms: 145, startMs: 1265, step: null },
      { ms: 90, startMs: 2600, step: null },
    ],
    droppedFrames: 40,
  };
  expect(judge(slow, WARM_UP_LIMITS)).toEqual([]);
  expect(judge(slow, LIMITS)).toHaveLength(5);
  expect(judge({ ...slow, steps: [], frames: 0 }, WARM_UP_LIMITS)).toHaveLength(1);
  expect(
    judge(
      { ...slow, reducedMotion: true, windowGlass: "mica", idleAnimations: 1 },
      WARM_UP_LIMITS,
      {
        motion: "required",
        glass: "nenhum",
      },
    ),
  ).toHaveLength(3);
});

test("the warm-up writes its numbers for the run summary, and what would be over the limit", () => {
  expect(warmUpSummary(good)).toContain("| aba Ponte | 24 | 300 |");
  expect(warmUpSummary(good)).toContain("Nenhum número passou do teto.");
  const slow = { ...good, steps: good.steps.map((each) => ({ ...each, ms: 80 })) };
  expect(warmUpSummary(slow)).toContain("Passaria do teto em: aba Ponte levou 80 ms");
});

test("the forced spring says what was not measured, and it has to have moved all four times", () => {
  const sheets = ["abrir a folha Novo agente", "fechar a folha", "apertar Parar", "Cancelar"];
  const moved = {
    ...good,
    droppedFrames: 32,
    steps: sheets.map((step) => ({ step, ms: 24, scriptMs: 8, settledMs: 310, droppedFrames: 8 })),
  };
  expect(springProblems(moved)).toEqual([]);
  expect(springSummary(moved)).toContain("| fechar a folha | 8 | 310 |");
  expect(springSummary(moved)).toContain("a mola não foi medida numa placa gráfica");
  const still = {
    ...moved,
    steps: moved.steps.map((each, at) => (at === 1 ? { ...each, settledMs: 24 } : each)),
  };
  expect(springProblems(still)).toEqual(["a mola devia andar nas 4 vezes, e andou em 3."]);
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
  expect(summary({ ...good, longTasks: [{ ms: 70, startMs: 9900, step: null }] })).toEqual([
    "do clique ao quadro: aba Ponte 24 ms (script 8) · Cancelar 31 ms (script 10).",
    "do clique ao fim da animação: aba Ponte 300 ms · Cancelar 300 ms.",
    "quadros perdidos em cada passo, até o fim da animação: aba Ponte 0 · Cancelar 0.",
    "no roteiro: 180 quadros, 2 com mais de 25 ms de intervalo.",
    "tarefas acima de 50 ms, da abertura ao fim da parada: 1 (70 ms aos 9900 ms, depois do roteiro, na parada).",
    "quadros acima de 50 ms: nenhum.",
    "parada por 5 s: 0 requestAnimationFrame e 0 animações rodando.",
    "as animações rodaram: nem o sistema nem o Movimento da Bridge pediram menos movimento.",
    "vidro da janela: Nenhum, com o desfoque dos cartões em CSS (o caso mais caro).",
    "aquecimento, em ms desde a abertura: o 1º quadro da página foi aos 1100 ms; a Presets de 1210 a 1245 ms (35 ms: 17 até o commit e 18 dele aos 2 quadros), fora do roteiro; a folha Novo agente de 1260 a 1290 ms (30 ms: 15 até o commit e 15 dele aos 2 quadros), fora do roteiro; a Ponte de 1300 a 1330 ms (30 ms: 15 até o commit e 15 dele aos 2 quadros), fora do roteiro; o roteiro foi de 1500 a 9800 ms.",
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

test("the warm-ups are read whole and said in words, inside or outside the route", () => {
  expect(summary(good)).toContain(
    "aquecimento, em ms desde a abertura: o 1º quadro da página foi aos 1100 ms; a Presets de 1210 a 1245 ms (35 ms: 17 até o commit e 18 dele aos 2 quadros), fora do roteiro; a folha Novo agente de 1260 a 1290 ms (30 ms: 15 até o commit e 15 dele aos 2 quadros), fora do roteiro; a Ponte de 1300 a 1330 ms (30 ms: 15 até o commit e 15 dele aos 2 quadros), fora do roteiro; o roteiro foi de 1500 a 9800 ms.",
  );
  const late = {
    ...good.warmUps,
    sheet: { fromMs: 1980, commitMs: 1995, toMs: 2010, step: null },
    routeFromMs: 1700,
  };
  expect(warmLine(late)).toContain(
    "a folha Novo agente de 1980 a 2010 ms (30 ms: 15 até o commit e 15 dele aos 2 quadros), dentro do roteiro, numa pausa entre passos",
  );
  expect(
    warmLine({ ...late, sheet: { fromMs: 1980, commitMs: 1995, toMs: 2010, step: "aba Ponte" } }),
  ).toContain("dentro do roteiro, no passo aba Ponte");
  expect(warmLine({ ...good.warmUps, presets: null })).toContain("a Presets não aqueceu");
  expect(parseReport({ ...good, warmUps: undefined })).toBeNull();
  expect(
    parseReport({
      ...good,
      warmUps: { ...good.warmUps, sheet: { fromMs: 9, commitMs: 6, toMs: 3, step: null } },
    }),
  ).toBeNull();
  expect(parseReport({ ...good, warmUps: { ...good.warmUps, presets: null } })).toEqual({
    ...good,
    warmUps: { ...good.warmUps, presets: null },
  });
});

test("the warm-ups must all be done within 3 s of the page's first frame, or the trace fails", () => {
  expect(judge(good)).toEqual([]);
  const lateButQuick = {
    presets: { fromMs: 3122, commitMs: 3143, toMs: 3164, step: null },
    sheet: { fromMs: 3222, commitMs: 3250, toMs: 3279, step: null },
    ponte: { fromMs: 3240, commitMs: 3260, toMs: 3279, step: null },
    routeFromMs: 3279,
    routeToMs: 7452,
    firstFrameMs: 3000,
  };
  expect(judge({ ...good, warmUps: lateButQuick })).toEqual([]);
  const slow = { ...good.warmUps, sheet: { fromMs: 4050, commitMs: 4085, toMs: 4120, step: null } };
  expect(judge({ ...good, warmUps: slow })).toEqual([
    "a folha Novo agente terminou de aquecer 3020 ms depois do 1º quadro da página (aos 4120 ms da abertura), o teto é 3000.",
  ]);
  const unknown = {
    ...good.warmUps,
    firstFrameMs: null,
    sheet: { fromMs: 2950, commitMs: 2985, toMs: 3020, step: null },
  };
  expect(judge({ ...good, warmUps: unknown })).toEqual([
    "a folha Novo agente terminou de aquecer 3020 ms depois do 1º quadro da página (aos 3020 ms da abertura), o teto é 3000.",
  ]);
  expect(warmLine(unknown)).toContain("a página não disse quando fez o 1º quadro");
  expect(parseReport({ ...good, warmUps: { ...good.warmUps, firstFrameMs: -1 } })).toBeNull();
  expect(judge({ ...good, warmUps: { ...good.warmUps, presets: null } })).toEqual([
    "a Presets não aqueceu.",
  ]);
  expect(judge({ ...good, warmUps: { ...good.warmUps, ponte: null } })).toEqual([
    "a Ponte não aqueceu.",
  ]);
  expect(parseReport({ ...good, warmUps: { ...good.warmUps, ponte: undefined } })).toBeNull();
});

test("a long task is placed where it fell: a step, a warm-up, before the route, between steps or in the idle check", () => {
  const warm = good.warmUps;
  const at = (startMs: number, step: string | null = null) =>
    taskPlace({ ms: 60, startMs, step }, warm);
  expect(at(1600, "aba Ponte")).toBe("no passo aba Ponte");
  expect(at(1200)).toBe("no aquecimento da Presets");
  expect(at(1250)).toBe("no aquecimento da folha Novo agente");
  expect(at(1295)).toBe("no aquecimento da Ponte");
  expect(at(800)).toBe("antes do 1º quadro da página");
  expect(at(1350)).toBe("antes do roteiro");
  expect(at(5000)).toBe("no roteiro, entre passos");
  expect(at(9800)).toBe("depois do roteiro, na parada");
  expect(taskPlace({ ms: 60, startMs: 800, step: null }, { ...warm, firstFrameMs: null })).toBe(
    "antes do roteiro",
  );
});

const longTaskAt = (startMs: number, ms = 70) => ({ ms, startMs, step: null });

test("the one long task allowed counts everything but the warm-ups, and a warm-up task has its own 100 ms ceiling", () => {
  expect(
    judge({ ...good, longTasks: [longTaskAt(1220), longTaskAt(1265), longTaskAt(5000)] }),
  ).toEqual([]);
  expect(judge({ ...good, longTasks: [longTaskAt(5000), longTaskAt(9900)] })).toEqual([
    "2 tarefas acima de 50 ms fora dos aquecimentos, o teto é 1.",
  ]);
  expect(judge({ ...good, longTasks: [longTaskAt(800), longTaskAt(1350)] })).toEqual([
    "2 tarefas acima de 50 ms fora dos aquecimentos, o teto é 1.",
  ]);
  expect(judge({ ...good, longTasks: [longTaskAt(1265, 130)] })).toEqual([
    "uma tarefa de 130 ms no aquecimento da folha Novo agente, o teto do aquecimento é 100.",
  ]);
  expect(LIMITS.warmTaskMs).toBe(100);
});
