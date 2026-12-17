import { expect, test } from "bun:test";
import {
  copyChoices,
  lineMood,
  moodOf,
  parseAgents,
  parseConfirmation,
  parseNote,
  sessionsLine,
  shownValues,
  shownWords,
  taskWords,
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
  resumeCommand: "claude --resume 7f3c2a10-0000-4000-8000-0000000000b1",
  opensTerminal: false,
  parked: null,
  role: null,
  seat: null,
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

const seat = {
  handle: "wren",
  channel: "side-project",
  task: { id: "T7", title: "Lista de sessões" },
  needsPerson: false,
  waiting: null,
};

test("the channels seat of a line is read whole, or the line is refused", () => {
  const view = parseAgents({
    computer: "windows",
    background: [{ ...line, role: "builder", seat }],
    inTerminal: [{ ...line, role: null, seat: null }],
    problem: null,
  });
  expect(view?.background[0]?.role).toBe("builder");
  expect(view?.background[0]?.seat).toEqual(seat);
  expect(view?.inTerminal[0]?.seat).toBeNull();
  expect(
    parseAgents({
      computer: "windows",
      background: [{ ...line, role: undefined, seat: undefined }],
      inTerminal: [],
      problem: null,
    })?.background[0]?.seat,
  ).toBeNull();
  for (const wrong of [
    { role: "boss" },
    { seat: "wren" },
    { seat: { ...seat, handle: 3 } },
    { seat: { ...seat, needsPerson: "yes" } },
    { seat: { ...seat, task: { id: "T7" } } },
    { seat: { ...seat, waiting: 31 } },
  ]) {
    expect(
      parseAgents({
        computer: "windows",
        background: [{ ...line, ...wrong }],
        inTerminal: [],
        problem: null,
      }),
    ).toBeNull();
  }
});

test("a seat waiting for the person turns the character to needs-you, and no task says so", () => {
  const working = { ...line, shown: "working" as const, role: null, seat };
  expect(lineMood(working)).toBe("working");
  expect(lineMood({ ...working, seat: { ...seat, needsPerson: true } })).toBe("needsYou");
  expect(lineMood({ ...working, seat: null })).toBe("working");
  expect(taskWords(seat)).toBe("Lista de sessões");
  expect(taskWords({ ...seat, task: null })).toBe("sem tarefa");
});

test("a line says whether it opens in the terminal, or it is refused", () => {
  const view = parseAgents({
    computer: "windows",
    background: [{ ...line, opensTerminal: true }],
    inTerminal: [],
    problem: null,
  });
  expect(view?.background[0]?.opensTerminal).toBe(true);
  for (const wrong of [{ opensTerminal: "yes" }, { opensTerminal: undefined }]) {
    expect(
      parseAgents({
        computer: "windows",
        background: [{ ...line, ...wrong }],
        inTerminal: [],
        problem: null,
      }),
    ).toBeNull();
  }
});

test("the menu copies only what the line has, and a resume command that is not text refuses the line", () => {
  const view = parseAgents({
    computer: "windows",
    background: [line],
    inTerminal: [],
    problem: null,
  });
  const parsed = view?.background[0];
  if (!parsed) throw new Error("the line did not parse");
  expect(parsed.resumeCommand).toBe("claude --resume 7f3c2a10-0000-4000-8000-0000000000b1");
  expect(copyChoices(parsed).map((choice) => choice.label)).toEqual([
    "Copiar comando de abrir",
    "Copiar a pasta",
    "Copiar sessão do Claude",
    "Copiar comando de retomar",
  ]);
  const bare = { ...parsed, attachCommand: null, sessionId: null, resumeCommand: null };
  expect(copyChoices(bare)).toEqual([
    { label: "Copiar a pasta", text: "C:\\Users\\dev\\code\\side-project" },
  ]);
  expect(
    parseAgents({
      computer: "windows",
      background: [{ ...line, resumeCommand: 7 }],
      inTerminal: [],
      problem: null,
    }),
  ).toBeNull();
});
