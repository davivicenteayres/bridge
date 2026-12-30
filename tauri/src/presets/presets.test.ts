import { expect, test } from "bun:test";
import {
  canSave,
  differsFromCcd,
  hasChanges,
  lineOf,
  needsConfirmation,
  parseChoices,
  parsePreset,
  parsePresets,
  roleOf,
  shortcutHint,
  summaryOf,
  windowStep,
  afterFirstFrame,
  coreCalls,
  effortsFor,
  modelGone,
  modelLabel,
  renewedChoices,
  keepPresets,
  keptPresets,
  warmPresets,
  toolChips,
  windowMarks,
  windowText,
  type PresetsState,
} from "./presets.ts";
import { choices, preset } from "./fixtures.ts";

const fromCore = {
  builtIn: false,
  contextWindow: 400000,
  effort: "xhigh",
  extraInstructions: "",
  id: "docs",
  model: "sonnet",
  name: "Docs",
  openFromOthers: true,
  openFromOutside: true,
  program: "claude",
  readOutside: true,
  shortcut: "doc",
  skipPermissions: false,
  tools: "full",
};

test("a preset from the core parses, and a missing role or Windows flag takes the default", () => {
  expect(parsePreset(fromCore)).toEqual({ ...fromCore, channelsRole: null, tools: "full" });
  const { openFromOutside: _, openFromOthers: _others, readOutside: _reads, ...old } = fromCore;
  expect(parsePreset(old)?.readOutside).toBe(false);
  expect(parsePreset({ ...fromCore, readOutside: null })?.readOutside).toBe(false);
  expect(parsePreset({ ...fromCore, readOutside: "sim" })).toBeNull();
  expect(parsePreset(old)?.openFromOutside).toBe(false);
  expect(parsePreset({ ...old, openFromOutside: true })?.openFromOthers).toBe(false);
  expect(parsePreset({ ...fromCore, openFromOthers: "sim" })).toBeNull();
  expect(parsePreset({ ...fromCore, openFromOutside: null })?.openFromOutside).toBe(false);
  expect(parsePreset({ ...fromCore, channelsRole: "lead" })?.channelsRole).toBe("lead");
});

test("anything off in a preset refuses it, and one bad preset refuses the list", () => {
  expect(parsePreset({ ...fromCore, tools: "some" })).toBeNull();
  expect(parsePreset({ ...fromCore, contextWindow: 1.5 })).toBeNull();
  expect(parsePreset({ ...fromCore, name: 3 })).toBeNull();
  expect(parsePreset({ ...fromCore, skipPermissions: "yes" })).toBeNull();
  expect(parsePreset({ ...fromCore, channelsRole: 7 })).toBeNull();
  expect(parsePreset([])).toBeNull();
  expect(parsePresets([fromCore, fromCore])).toHaveLength(2);
  expect(parsePresets([fromCore, { ...fromCore, id: 1 }])).toBeNull();
  expect(parsePresets({})).toBeNull();
});

test("the choices parse whole or not at all", () => {
  const raw = JSON.parse(JSON.stringify(choices)) as unknown;
  expect(parseChoices(raw)).toEqual(choices);
  expect(parseChoices({ ...choices, roles: [{ id: "lead", label: "Lead" }] })).toBeNull();
  expect(parseChoices({ ...choices, windowMax: "1" })).toBeNull();
  expect(parseChoices({ ...choices, leanTools: [1] })).toBeNull();
});

test("a change is any field, and saving needs a change and a name", () => {
  const saved = preset();
  expect(hasChanges(saved, saved)).toBe(false);
  expect(hasChanges(preset({ openFromOutside: true }), saved)).toBe(true);
  expect(hasChanges(preset({ channelsRole: null }), saved)).toBe(true);
  expect(canSave(preset({ name: "Outro" }), saved)).toBe(true);
  expect(canSave(preset({ name: "  " }), saved)).toBe(false);
  expect(canSave(saved, saved)).toBe(false);
});

test("Voltar ao ccd shows only on a built-in that moved away from the ccd", () => {
  expect(differsFromCcd(preset(), choices)).toBe(false);
  expect(differsFromCcd(preset({ name: "Meu builder" }), choices)).toBe(false);
  expect(differsFromCcd(preset({ effort: "xhigh" }), choices)).toBe(true);
  expect(differsFromCcd(preset({ builtIn: false, effort: "xhigh" }), choices)).toBe(false);
  expect(differsFromCcd(preset({ id: "other", effort: "xhigh" }), choices)).toBe(false);
});

test("only turning acting-without-asking on, from off, asks first", () => {
  expect(needsConfirmation(true, preset())).toBe(true);
  expect(needsConfirmation(false, preset())).toBe(false);
  expect(needsConfirmation(true, preset({ skipPermissions: true }))).toBe(false);
});

test("the words match the Swift editor", () => {
  expect(shortcutHint("")).toBe("sem atalho");
  expect(shortcutHint("lead")).toBe("o lead é um só");
  expect(shortcutHint("b")).toBe("os agentes viram b-1, b-2, b-3…");
  expect(windowText(200_000)).toBe("200 mil");
  expect(windowText(1_000_000)).toBe("1 milhão");
  expect(summaryOf(preset(), choices)).toBe("Escreve código e roda testes");
  expect(summaryOf(preset({ builtIn: false }), choices)).toBe("Criado por você");
  expect(lineOf(preset({ effort: "xhigh" }), choices)).toBe("Opus 5.6 · extra · 200 mil");
  expect(roleOf(preset())).toBe("builder");
  expect(roleOf(preset({ channelsRole: "nobody" }))).toBeNull();
});

test("the window slider snaps to 50 mil inside 200 mil and 1 milhão", () => {
  expect(windowStep(50_000)).toBe(200_000);
  expect(windowStep(424_000)).toBe(400_000);
  expect(windowStep(5_000_000_000)).toBe(1_000_000);
});

test("the chips follow the Mac: the lean list with context7, and what stays out", () => {
  expect(toolChips("lean", ["Bash", "Read"])).toEqual([
    { text: "Bash", on: true },
    { text: "Read", on: true },
    { text: "context7", on: true },
    { text: "Skills", on: false },
    { text: "Artifacts", on: false },
    { text: "outros MCPs", on: false },
  ]);
  expect(toolChips("full", ["Bash"]).map((chip) => chip.text)).toEqual([
    "todas as ferramentas",
    "Skills",
    "todos os MCPs",
  ]);
  expect(windowMarks.map(windowText)).toEqual([
    "200 mil",
    "400 mil",
    "600 mil",
    "800 mil",
    "1 milhão",
  ]);
});

test("the presets seen stay kept between visits to the tab, and an equal answer keeps the same object", () => {
  const calls = { ...coreCalls };
  expect(keptPresets(calls)).toEqual({ state: "looking" });
  const seen: PresetsState = { state: "seen", presets: [preset()], choices };
  expect(keepPresets(calls, seen)).toBe(seen);
  expect(keptPresets(calls)).toBe(seen);
  const again: PresetsState = { state: "seen", presets: [preset()], choices };
  expect(keepPresets(calls, again)).toBe(seen);
  const failed: PresetsState = { state: "failed", why: "não deu" };
  expect(keepPresets(calls, failed)).toBe(failed);
  expect(keptPresets(calls)).toBe(seen);
  const changed: PresetsState = { state: "seen", presets: [preset({ name: "Outro" })], choices };
  expect(keepPresets(calls, changed)).toBe(changed);
  expect(keptPresets(calls)).toBe(changed);
  expect(keptPresets({ ...coreCalls })).toEqual({ state: "looking" });
});

test("the presets are read once when the Bridge opens, so even the first visit to the tab starts from them", async () => {
  let asked = 0;
  const calls = {
    ...coreCalls,
    list: async () => {
      asked += 1;
      return [fromCore];
    },
    choices: async () => choices,
  };
  const warmed = await warmPresets(calls);
  expect(warmed.state).toBe("seen");
  expect(keptPresets(calls)).toBe(warmed);
  expect(asked).toBe(1);
  const broken = { ...calls, list: async () => Promise.reject("o núcleo recusou") };
  expect(await warmPresets(broken)).toEqual({ state: "failed", why: "o núcleo recusou" });
  expect(keptPresets(broken)).toEqual({ state: "looking" });
});

test("the read at start waits for the first frame to be painted, so it never delays the window", () => {
  const order: string[] = [];
  const frames: (() => void)[] = [];
  const laters: (() => void)[] = [];
  afterFirstFrame(
    () => order.push("read"),
    (next) => frames.push(next),
    (next) => laters.push(next),
  );
  expect(order).toEqual([]);
  frames.shift()?.();
  expect(order).toEqual([]);
  laters.shift()?.();
  expect(order).toEqual(["read"]);
});

test("a version and a family the code does not know show up, and a family that left warns without a swap", async () => {
  const newer = {
    ...choices,
    models: [
      { id: "opus", label: "Opus 6", efforts: ["medium"] },
      { id: "saga", label: "Saga 1", efforts: [] },
    ],
  };
  const renewed = await renewedChoices(async () => newer);
  expect(renewed).toEqual(newer);
  if (renewed === null) return;
  expect(lineOf(preset(), renewed)).toBe("Opus 6 · médio · 200 mil");
  expect(lineOf(preset({ model: "saga" }), renewed)).toBe("Saga 1 · médio · 200 mil");
  expect(modelGone(renewed, "saga")).toBeNull();
  expect(modelLabel(renewed, "sonnet")).toBe("Sonnet");
  expect(modelGone(renewed, "sonnet")).toContain("O modelo Sonnet não está na lista");
});

const ids = (model: string, chosen: string) =>
  effortsFor(choices, model, chosen).map((effort) => effort.id);

test("a model shows only the efforts it takes, plus the one already chosen", () => {
  expect(ids("sonnet", "medium")).toEqual(["medium"]);
  expect(ids("sonnet", "xhigh")).toEqual(["medium", "xhigh"]);
  expect(ids("saga", "medium")).toEqual(["medium", "xhigh"]);
});

test("a question that fails or comes back strange leaves the list as it was", async () => {
  expect(await renewedChoices(async () => Promise.reject("sem resposta"))).toBeNull();
  expect(await renewedChoices(async () => ({ models: 3 }))).toBeNull();
  const noEfforts = { ...choices, models: [{ id: "opus", label: "Opus 6" }] };
  expect(parseChoices(noEfforts)).toBeNull();
});
