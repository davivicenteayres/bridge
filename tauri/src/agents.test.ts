import { expect, test } from "bun:test";
import {
  moodOf,
  parseLine,
  runningFor,
  runningWords,
  parseAgents,
  parseConfirmation,
  parseNote,
  sessionsLine,
  shownValues,
  shownWords,
  type AgentsView,
} from "./agents.ts";

const line = {
  id: "7f3c2a10-0000-4000-8000-0000000000b1",
  label: "side-project-b1",
  folder: "C:\\Users\\dev\\code\\side-project",
  folderName: "side-project",
  shortId: "4c86d518",
  sessionId: "7f3c2a10-0000-4000-8000-0000000000b1",
  shown: "needsYou",
  inTerminal: false,
  canResume: false,
  endAction: "Parar",
  attachCommand: "claude attach 4c86d518",
  parked: null,
};

test("the answer from the core is checked before it becomes a type", () => {
  const view = parseAgents({
    computer: "windows",
    background: [line],
    inTerminal: [],
    problem: null,
  });
  expect(view?.background[0]?.shown).toBe("needsYou");
  expect(
    parseAgents({ computer: "windows", background: [line], inTerminal: [] })?.problem,
  ).toBeNull();
  for (const bad of [
    null,
    [],
    { computer: "linux", background: [], inTerminal: [], problem: null },
    { computer: "mac", background: [{ ...line, shown: "dancing" }], inTerminal: [], problem: null },
    { computer: "mac", background: [{ ...line, canResume: "yes" }], inTerminal: [], problem: null },
    { computer: "mac", background: [{ ...line, shortId: 7 }], inTerminal: [], problem: null },
    { computer: "mac", background: [{ ...line, endAction: true }], inTerminal: [], problem: null },
    { computer: "mac", background: [{ ...line, parked: 1 }], inTerminal: [], problem: null },
    { computer: "mac", background: "x", inTerminal: [], problem: null },
    { computer: "mac", background: [], inTerminal: [], problem: 3 },
  ]) {
    expect(parseAgents(bad)).toBeNull();
  }
});

test("every state has the Mac Bridge's word and a face", () => {
  expect(shownValues.map(shownWords)).toEqual([
    "trabalhando",
    "esperando",
    "precisa de você",
    "dormindo",
    "parada",
    "falhou",
    "sem estado",
  ]);
  expect(moodOf("needsYou")).toBe("needsYou");
  expect(moodOf("asleep")).toBe("resting");
  expect(moodOf("working")).toBe("working");
});

test("the line under the title counts both blocks", () => {
  expect(sessionsLine(counted(0, 0))).toBe("Nenhuma sessão aqui.");
  expect(sessionsLine(counted(1, 0))).toBe("1 sessão em segundo plano.");
  expect(sessionsLine(counted(2, 7))).toBe("2 sessões em segundo plano · 7 no terminal.");
  expect(sessionsLine(counted(0, 1))).toBe("1 no terminal.");
});

function parseAgentsLine() {
  const parsed = parseAgents({
    computer: "mac",
    background: [line],
    inTerminal: [],
    problem: null,
  });
  const first = parsed?.background[0];
  if (!first) throw new Error("a linha de exemplo devia passar");
  return first;
}

function counted(background: number, terminal: number): AgentsView {
  return {
    computer: "mac",
    background: Array.from({ length: background }, () => parseAgentsLine()),
    inTerminal: Array.from({ length: terminal }, () => parseAgentsLine()),
    problem: null,
  };
}

test("the confirmation and the note of a stop are checked too", () => {
  const asked = { title: "Parar a sessão b1?", action: "Parar", message: "A sessão para no Mac." };
  expect(parseConfirmation(asked)).toEqual(asked);
  expect(parseConfirmation({ ...asked, action: 1 })).toBeNull();
  expect(parseConfirmation(null)).toBeNull();
  expect(parseNote({ text: "A sessão b1 saiu da lista do Mac.", problem: false })).toEqual({
    text: "A sessão b1 saiu da lista do Mac.",
    problem: false,
  });
  expect(parseNote({ text: "x", problem: "no" })).toBeNull();
  expect(parseNote("x")).toBeNull();
});

test("how long a session has run reads like the Mac's Format.running", () => {
  const cases: [number, string][] = [
    [0, "agora"],
    [59, "agora"],
    [60, "1 min"],
    [3599, "59 min"],
    [3600, "1 h"],
    [3600 + 60, "1 h 1 min"],
    [86_399, "23 h 59 min"],
    [86_400, "1 d 0 h"],
    [3 * 86_400 + 5 * 3600 + 59, "3 d 5 h"],
    [-30, "agora"],
  ];
  for (const [seconds, words] of cases) expect(runningWords(seconds)).toBe(words);
});

test("the start of a running session is checked before it becomes a number", () => {
  const base = {
    id: "a-1",
    label: "side-project-b1",
    folder: "/home/dev/side-project",
    folderName: "side-project",
    shortId: null,
    sessionId: null,
    shown: "working",
    inTerminal: false,
    canResume: false,
    endAction: null,
    attachCommand: null,
    parked: null,
  };
  expect(parseLine({ ...base, runningSinceMs: 1_797_268_338_669 })?.runningSinceMs).toBe(
    1_797_268_338_669,
  );
  expect(parseLine({ ...base, runningSinceMs: null })?.runningSinceMs).toBeNull();
  expect(parseLine(base)?.runningSinceMs).toBeNull();
  for (const bad of ["1797268338669", -1, Number.NaN, Number.POSITIVE_INFINITY]) {
    expect(parseLine({ ...base, runningSinceMs: bad })).toBeNull();
  }
  const started = parseLine({ ...base, runningSinceMs: 1_000_000 });
  expect(started === null ? null : runningFor(started, 1_000_000 + 90_000)).toBe("1 min");
  expect(runningFor({ ...base, shown: "working", runningSinceMs: null }, 5)).toBeNull();
});
