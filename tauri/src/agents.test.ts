import { expect, test } from "bun:test";
import {
  copyChoices,
  lookKey,
  moodOf,
  parseAgents,
  parseConfirmation,
  parseLine,
  parseNote,
  runningFor,
  runningWords,
  agentsLine,
  sessionCount,
  shownHint,
  resumedNote,
  shownValues,
  shownWords,
  shownTint,
  stillTrue,
  type AgentLine,
  type AgentsView,
  type Note,
  type Up,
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
  endAction: "stop",
  attachCommand: "claude attach 4c86d518",
  resumeCommand: "claude --resume 7f3c2a10-0000-4000-8000-0000000000b1",
  opensTerminal: false,
  goesToTerminal: false,
  parked: null,
  role: null,
  runningSinceMs: null,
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
    "pronto",
    "trabalhando",
    "esperando",
    "precisa de você",
    "precisa de você · não está rodando",
    "dormindo",
    "parado",
    "falhou",
    "sem estado",
  ]);
  expect(moodOf("needsYou")).toBe("needsYou");
  expect(moodOf("asleep")).toBe("resting");
  expect(moodOf("ready")).toBe("resting");
  expect(shownTint("ready")).toBe("gray");
  expect(shownHint("ready")).toBe("Aberto, esperando a primeira mensagem.");
  expect(shownHint("needsYou")).toBeUndefined();
  expect(moodOf("working")).toBe("working");
  expect(moodOf("leftWaiting")).toBe("resting");
  expect(shownTint("leftWaiting")).toBe("orange");
  expect(shownHint("leftWaiting")).toContain("continuar a mesma conversa");
});

const seenAs = (one: Partial<AgentLine>): AgentsView => ({
  computer: "windows",
  background: [{ ...(line as AgentLine), shortId: "7c5dcf5d", ...one }],
  inTerminal: [],
  problem: null,
});
const waits = (seen: Up): Note => ({
  text: "x",
  problem: false,
  waits: { shortId: "7c5dcf5d", seen, stays: null },
});

test("what was said of an agent not yet running goes away when the list shows it running", () => {
  const without = seenAs({ shown: "leftWaiting", runningSinceMs: null });
  const running = seenAs({ shown: "working", runningSinceMs: 5 });
  const nobody: AgentsView = { ...without, background: [] };
  for (const seen of ["notYet", "failed", "unseen"] as const) {
    expect(stillTrue(waits(seen), without)).toEqual(waits(seen));
    expect(stillTrue(waits(seen), running)).toBeNull();
  }
  expect(stillTrue(waits("notYet"), nobody)).toBeNull();
  expect(stillTrue(waits("unseen"), nobody)).toEqual(waits("unseen"));
  expect(stillTrue({ text: "x", problem: false }, running)).not.toBeNull();
});

test("the state says whether it is running, even when the list gives no hour", () => {
  for (const shown of ["ready", "working", "waiting", "needsYou", "stopped"] as const) {
    expect(stillTrue(waits("notYet"), seenAs({ shown, runningSinceMs: null }))).toBeNull();
  }
  for (const shown of ["leftWaiting", "asleep", "failed", "unknown"] as const) {
    const note = waits("notYet");
    expect(stillTrue(note, seenAs({ shown, runningSinceMs: null }))).toEqual(note);
  }
  const failed = seenAs({ shown: "failed", runningSinceMs: 5 });
  expect(stillTrue(waits("failed"), failed)).toEqual(waits("failed"));
});

test("a list that could not be read takes back nothing that was said", () => {
  const unread: AgentsView = { ...seenAs({}), background: [], problem: "sem daemon" };
  for (const seen of ["notYet", "failed", "unseen"] as const) {
    expect(stillTrue(waits(seen), unread)).toEqual(waits(seen));
  }
});

test("what is still true of an agent that is now running stays on its own", () => {
  const said = { shortId: "7c5dcf5d", seen: "notYet", stays: "y" } as const;
  const note: Note = { ...waits("notYet"), waits: said };
  const running = seenAs({ shown: "working", runningSinceMs: 5 });
  expect(stillTrue(note, running)).toEqual({ text: "y", problem: false });
});

test("resuming says when what came back is a copy", () => {
  expect(resumedNote(null)).toEqual({ text: "Retomado.", problem: false });
  expect(resumedNote("abriu uma cópia")).toEqual({ text: "abriu uma cópia", problem: true });
  expect(resumedNote(3).problem).toBe(true);
});

test("the card header counts like the Mac: the sessions, then how many are in a terminal", () => {
  expect(sessionCount(0, 0)).toBe("nenhum agente");
  expect(sessionCount(1, 0)).toBe("1 agente");
  expect(sessionCount(3, 0)).toBe("3 agentes");
  expect(sessionCount(1, 1)).toBe("1 agente · 1 num terminal");
  expect(sessionCount(0, 2)).toBe("0 agentes · 2 num terminal");
});

test("the page header says it in one line like the Mac: this computer first, then the other one", () => {
  const windows = { name: "Windows", agents: 3 };
  expect(agentsLine(windows, { name: "Mac", agents: 1 })).toBe("3 agentes no Windows, 1 no Mac.");
  expect(agentsLine({ name: "Windows", agents: 1 }, null)).toBe("1 agente no Windows.");
  expect(agentsLine({ name: "Windows", agents: 0 }, { name: "Mac", agents: 0 })).toBe(
    "0 agentes no Windows, 0 no Mac.",
  );
});

test("the confirmation and the note of a stop are checked too", () => {
  const asked = { title: "Parar o agente b1?", action: "Parar", message: "O agente para no Mac." };
  expect(parseConfirmation(asked)).toEqual(asked);
  expect(parseConfirmation({ ...asked, action: 1 })).toBeNull();
  expect(parseConfirmation(null)).toBeNull();
  expect(parseNote({ text: "O agente b1 saiu da lista do Mac.", problem: false })).toEqual({
    text: "O agente b1 saiu da lista do Mac.",
    problem: false,
  });
  expect(parseNote({ text: "x", problem: "no" })).toBeNull();
  expect(parseNote("x")).toBeNull();
});

const withRole = (role: unknown) =>
  parseAgents({
    computer: "windows",
    background: [{ ...line, role }],
    inTerminal: [],
    problem: null,
  });

test("the character of a line is one the app knows, or the line is refused", () => {
  expect(withRole("builder")?.background[0]?.role).toBe("builder");
  expect(withRole(null)?.background[0]?.role).toBeNull();
  expect(withRole(undefined)?.background[0]?.role).toBeNull();
  expect(withRole("boss")).toBeNull();
});

test("a line says whether it goes to its terminal, or it is refused", () => {
  const open = { ...line, inTerminal: true, goesToTerminal: true };
  const view = parseAgents({
    computer: "windows",
    background: [],
    inTerminal: [open],
    problem: null,
  });
  expect(view?.inTerminal[0]?.goesToTerminal).toBe(true);
  for (const wrong of [{ goesToTerminal: "yes" }, { goesToTerminal: undefined }]) {
    expect(
      parseAgents({
        computer: "windows",
        background: [],
        inTerminal: [{ ...open, ...wrong }],
        problem: null,
      }),
    ).toBeNull();
  }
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
    "Copiar o id da conversa",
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
    resumeCommand: null,
    opensTerminal: false,
    goesToTerminal: false,
    parked: null,
    role: null,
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
  expect(runningFor({ ...base, shown: "asleep", runningSinceMs: null }, 5)).toBe("–");
});

test("an idle list redraws at most once a minute, so the running time moves without a redraw on every look", () => {
  const answer = { computer: "windows", background: [], inTerminal: [], problem: null };
  const minute = 1_797_268_320_000;
  expect(lookKey(answer, minute)).toBe(lookKey(answer, minute + 59_999));
  expect(lookKey(answer, minute + 60_000)).not.toBe(lookKey(answer, minute));
  expect(lookKey({ ...answer, problem: "x" }, minute)).not.toBe(lookKey(answer, minute));
});

test("every state's pill has its own color in the page, and the failed one is red", async () => {
  const css = await Bun.file(new URL("./style.css", import.meta.url)).text();
  const states = [
    "working",
    "waiting",
    "needsYou",
    "asleep",
    "stopped",
    "failed",
    "unknown",
  ] as const;
  for (const state of states) {
    const rule = new RegExp(`\\.pill\\.${shownTint(state)}[ ,][^}]*background:`);
    expect([state, rule.test(css)]).toEqual([state, true]);
  }
  expect(shownTint("failed")).toBe("red");
  expect(css).toMatch(/\.pill\.red \{\s*color: var\(--red-text\);/);
});
