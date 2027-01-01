import { expect, test } from "bun:test";
import {
  advance,
  freeMessage,
  unseenAgents,
  parkedLine,
  parseEvent,
  parseMode,
  startProgress,
  type ModeEvent,
} from "./windowsMode.ts";

test("the state of the Windows is checked before it becomes a type", () => {
  expect(parseMode({ free: true, parked: 2, problem: null, turnWaitMinutes: 3 })).toEqual({
    free: true,
    parked: 2,
    problem: null,
    turnWaitMinutes: 3,
  });
  expect(
    parseMode({ free: false, parked: 0, problem: "Não consegui ler o diário", turnWaitMinutes: 3 }),
  ).toEqual({
    free: false,
    parked: 0,
    problem: "Não consegui ler o diário",
    turnWaitMinutes: 3,
  });
  expect(parseMode({ free: "sim", parked: 0, problem: null })).toBeNull();
  expect(parseMode({ free: true, parked: -1, problem: null })).toBeNull();
  expect(parseMode({ free: true, parked: 1.5, problem: null })).toBeNull();
  expect(parseMode({ free: true, parked: 2, problem: null })).toBeNull();
  expect(parseMode(null)).toBeNull();
});

test("each event from the core is read as the Rust sends it, and anything else is dropped", () => {
  expect(parseEvent({ kind: "plan", steps: ["resumeSessions", "waitTurns"] })).toEqual({
    kind: "plan",
    steps: ["resumeSessions", "waitTurns"],
  });
  expect(
    parseEvent({ kind: "step", step: "waitTurns", state: { is: "done", text: null } }),
  ).toEqual({
    kind: "step",
    step: "waitTurns",
    state: { is: "done", text: null },
  });
  expect(parseEvent({ kind: "step", step: "stopSessions", state: { is: "running" } })).toEqual({
    kind: "step",
    step: "stopSessions",
    state: { is: "running", text: null },
  });
  expect(
    parseEvent({ kind: "finished", ok: true, message: "O Windows voltou ao trabalho" }),
  ).toEqual({
    kind: "finished",
    ok: true,
    message: "O Windows voltou ao trabalho",
  });
  expect(parseEvent({ kind: "plan", steps: ["reachWindows"] })).toBeNull();
  expect(parseEvent({ kind: "step", step: "waitTurns", state: { is: "maybe" } })).toBeNull();
  expect(parseEvent({ kind: "output", step: "waitTurns", text: 3 })).toBeNull();
  expect(parseEvent({ kind: "waiting", step: "waitTurns", text: "ainda trabalhando: b1" })).toEqual(
    { kind: "waiting", step: "waitTurns", text: "ainda trabalhando: b1" },
  );
  expect(parseEvent({ kind: "waiting", step: "waitTurns", text: null })).toBeNull();
  expect(parseEvent({ kind: "waiting", step: "other", text: "x" })).toBeNull();
  expect(parseEvent({ kind: "other" })).toBeNull();
});

test("the progress follows the plan, step by step, and ends with the message", () => {
  const events: ModeEvent[] = [
    { kind: "plan", steps: ["listSessions", "waitTurns"] },
    { kind: "step", step: "listSessions", state: { is: "running", text: null } },
    { kind: "step", step: "listSessions", state: { is: "done", text: "1 rodando, 0 dormindo" } },
    { kind: "output", step: "waitTurns", text: "ainda trabalhando: b1" },
    { kind: "finished", ok: true, message: "O Windows está livre · 1 agente guardado" },
  ];
  const progress = events.reduce(advance, startProgress);
  expect(progress.lines.map((line) => [line.title, line.state?.is ?? null, line.outputs])).toEqual([
    ["Ver os agentes abertos", "done", []],
    ["Esperar os turnos acabarem", null, ["ainda trabalhando: b1"]],
  ]);
  expect(progress.lines[0]?.state?.text).toBe("1 rodando, 0 dormindo");
  expect(progress.finished).toEqual({
    ok: true,
    message: "O Windows está livre · 1 agente guardado",
  });
});

test("the wait promised in the confirmation is the one the core sends", () => {
  expect(freeMessage("free", 2, 5)).toContain("(até 5 min)");
  expect(freeMessage("free", "unseen", 5)).toBe(unseenAgents());
  expect(freeMessage("freeNow", "unseen", 5)).toBe(unseenAgents());
  expect(unseenAgents()).toBe("Não consegui ver os agentes deste Windows. Liberar mesmo assim?");
});

test("the confirmation says the same as the Mac Bridge", () => {
  expect(freeMessage("free", 0, 3)).toBe(
    "Nenhum agente está rodando lá. A memória do Windows fica livre.",
  );
  expect(freeMessage("free", 1, 3)).toBe(
    "1 agente fica estacionado: eles esperam terminar o que estão fazendo (até 3 min) e retomam quando o Windows voltar ao trabalho. Se alguém não terminar, a Bridge pergunta antes de parar.",
  );
  expect(freeMessage("freeNow", 3, 3)).toBe(
    "3 agentes ficam estacionados agora: eles param no meio do que estiverem fazendo, e a memória do Windows fica livre já.",
  );
  expect(parkedLine({ free: true, parked: 2, problem: null, turnWaitMinutes: 3 })).toBe(
    "O Windows está livre · 2 agentes guardados.",
  );
  expect(parkedLine({ free: true, parked: 0, problem: null, turnWaitMinutes: 3 })).toBe(
    "O Windows está livre.",
  );
});

test("ten rounds of the same wait show one line, which changes when who works changes", () => {
  const plan: ModeEvent[] = [
    { kind: "plan", steps: ["listSessions", "waitTurns"] },
    { kind: "step", step: "waitTurns", state: { is: "running", text: null } },
  ];
  const rounds: ModeEvent[] = Array.from({ length: 10 }, (_, round) => ({
    kind: "waiting",
    step: "waitTurns",
    text: `ainda trabalhando: b1, b2 · esperando há ${round * 5} s`,
  }));
  const waited = [...plan, ...rounds].reduce(advance, startProgress);
  const line = waited.lines[1];
  expect(line?.outputs).toEqual([]);
  expect(line?.waiting).toBe("ainda trabalhando: b1, b2 · esperando há 45 s");

  const fewer = advance(waited, {
    kind: "waiting",
    step: "waitTurns",
    text: "ainda trabalhando: b1 · esperando há 50 s",
  });
  expect(fewer.lines[1]?.waiting).toBe("ainda trabalhando: b1 · esperando há 50 s");
  expect(fewer.lines[1]?.outputs).toEqual([]);

  const done = advance(fewer, {
    kind: "step",
    step: "waitTurns",
    state: { is: "done", text: null },
  });
  expect(done.lines[1]?.waiting).toBeNull();
  expect(done.lines[0]?.waiting).toBeNull();
});
