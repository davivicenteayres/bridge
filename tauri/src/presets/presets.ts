import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { roles, type Role } from "../characters/characters.ts";
import { windowsAgentList } from "../words/agents.ts";
import {
  presetBits,
  presetFields,
  presetHints,
  presetProblems,
  presetRoles,
  presetsPage,
} from "../words/presets.ts";

export type Tools = "lean" | "full";

export type Preset = {
  builtIn: boolean;
  role: string | null;
  contextWindow: number;
  effort: string;
  extraInstructions: string;
  id: string;
  model: string;
  name: string;
  openFromOthers: boolean;
  openFromOutside: boolean;
  program: string;
  readOutside: boolean;
  shortcut: string;
  skipPermissions: boolean;
  tools: Tools;
};

export type Choice = { id: string; label: string };

export type ModelChoice = Choice & { efforts: string[] };

export type RoleChoice = Choice & { summary: string };

export type Choices = {
  builtIns: Preset[];
  models: ModelChoice[];
  efforts: Choice[];
  roles: RoleChoice[];
  leanTools: string[];
  windowMin: number;
  windowMax: number;
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function all<T>(value: unknown, parse: (item: unknown) => T | null): T[] | null {
  if (!Array.isArray(value)) return null;
  const items = value.map(parse);
  return items.every((item) => item !== null) ? items.filter((item) => item !== null) : null;
}

export function parsePreset(value: unknown): Preset | null {
  if (!isRecord(value)) return null;
  const v = value;
  const texts = ["effort", "extraInstructions", "id", "model", "name", "program", "shortcut"];
  const flags = ["builtIn", "skipPermissions"];
  if (texts.some((key) => typeof v[key] !== "string")) return null;
  if (flags.some((key) => typeof v[key] !== "boolean")) return null;
  const role = v["role"] ?? null;
  const outside = v["openFromOutside"] ?? false;
  const others = v["openFromOthers"] ?? false;
  const reads = v["readOutside"] ?? false;
  const tools = v["tools"];
  const window = v["contextWindow"];
  if (role !== null && typeof role !== "string") return null;
  if (typeof others !== "boolean" || typeof outside !== "boolean" || typeof reads !== "boolean")
    return null;
  if (tools !== "lean" && tools !== "full") return null;
  if (typeof window !== "number" || !Number.isInteger(window)) return null;
  return {
    builtIn: v["builtIn"] === true,
    role,
    contextWindow: window,
    effort: String(v["effort"]),
    extraInstructions: String(v["extraInstructions"]),
    id: String(v["id"]),
    model: String(v["model"]),
    name: String(v["name"]),
    openFromOthers: others,
    openFromOutside: outside,
    program: String(v["program"]),
    readOutside: reads,
    shortcut: String(v["shortcut"]),
    skipPermissions: v["skipPermissions"] === true,
    tools,
  };
}

export function parsePresets(value: unknown): Preset[] | null {
  return all(value, parsePreset);
}

function parseChoice(value: unknown): Choice | null {
  if (!isRecord(value)) return null;
  const { id, label } = value;
  return typeof id === "string" && typeof label === "string" ? { id, label } : null;
}

function parseModelChoice(value: unknown): ModelChoice | null {
  const choice = parseChoice(value);
  if (choice === null || !isRecord(value)) return null;
  const efforts = all(value["efforts"], (item) => (typeof item === "string" ? item : null));
  return efforts === null ? null : { ...choice, efforts };
}

function parseRoleChoice(value: unknown): RoleChoice | null {
  const choice = parseChoice(value);
  if (choice === null || !isRecord(value) || typeof value["summary"] !== "string") return null;
  return { ...choice, summary: value["summary"] };
}

export function parseChoices(value: unknown): Choices | null {
  if (!isRecord(value)) return null;
  const builtIns = parsePresets(value["builtIns"]);
  const models = all(value["models"], parseModelChoice);
  const efforts = all(value["efforts"], parseChoice);
  const roleChoices = all(value["roles"], parseRoleChoice);
  const leanTools = all(value["leanTools"], (item) => (typeof item === "string" ? item : null));
  const { windowMin, windowMax } = value;
  if (
    builtIns === null ||
    models === null ||
    efforts === null ||
    roleChoices === null ||
    leanTools === null ||
    typeof windowMin !== "number" ||
    typeof windowMax !== "number"
  ) {
    return null;
  }
  return { builtIns, models, efforts, roles: roleChoices, leanTools, windowMin, windowMax };
}

const fields = [
  "builtIn",
  "role",
  "contextWindow",
  "effort",
  "extraInstructions",
  "id",
  "model",
  "name",
  "openFromOthers",
  "openFromOutside",
  "program",
  "readOutside",
  "shortcut",
  "skipPermissions",
  "tools",
] as const satisfies readonly (keyof Preset)[];

const ccdFields = [
  "model",
  "effort",
  "contextWindow",
  "tools",
  "skipPermissions",
  "extraInstructions",
] as const satisfies readonly (keyof Preset)[];

export function hasChanges(draft: Preset, saved: Preset): boolean {
  return fields.some((key) => draft[key] !== saved[key]);
}

export function canSave(draft: Preset, saved: Preset): boolean {
  return hasChanges(draft, saved) && draft.name.trim() !== "";
}

export function differsFromCcd(saved: Preset, choices: Choices): boolean {
  const ccd = choices.builtIns.find((preset) => preset.id === saved.id);
  if (!saved.builtIn || ccd === undefined) return false;
  return ccdFields.some((key) => saved[key] !== ccd[key]);
}

export function needsConfirmation(turningOn: boolean, saved: Preset): boolean {
  return turningOn && !saved.skipPermissions;
}

export function roleOf(preset: Preset): Role | null {
  return roles.find((role) => role === preset.role) ?? null;
}

export function summaryOf(preset: Preset, choices: Choices): string {
  const role = choices.roles.find((choice) => choice.id === preset.role);
  return preset.builtIn && role !== undefined ? role.summary : presetRoles.yours();
}

export function shortcutHint(shortcut: string): string {
  if (shortcut === "") return presetBits.noShortcut();
  if (shortcut === "lead") return presetsPage.oneLead();
  return presetsPage.turnInto({ name: shortcut });
}

export function windowText(tokens: number): string {
  return tokens >= 1_000_000
    ? presetBits.million()
    : presetBits.thousands({ tokens: String(Math.floor(tokens / 1000)) });
}

export const windowSlider = { min: 200_000, max: 1_000_000, step: 50_000 } as const;

export const windowMarks: readonly number[] = [200_000, 400_000, 600_000, 800_000, 1_000_000];

export type ToolChip = { text: string; on: boolean };

export function toolChips(tools: Tools, leanTools: readonly string[]): ToolChip[] {
  if (tools === "full") {
    return [presetHints.allTools(), "Skills", presetFields.allMcps()].map((text) => ({
      text,
      on: true,
    }));
  }
  return [
    ...[...leanTools, "context7"].map((text) => ({ text, on: true })),
    ...["Skills", "Artifacts", presetFields.otherMcps()].map((text) => ({ text, on: false })),
  ];
}

export function windowStep(value: number): number {
  const stepped = Math.round(value / windowSlider.step) * windowSlider.step;
  return Math.min(Math.max(stepped, windowSlider.min), windowSlider.max);
}

export function labelOf(list: Choice[], id: string): string {
  return list.find((choice) => choice.id === id)?.label ?? id;
}

export function modelLabel(choices: Choices, model: string): string {
  const known = choices.models.find((choice) => choice.id === model);
  return known?.label ?? model.charAt(0).toUpperCase() + model.slice(1);
}

export function modelGone(choices: Choices, model: string): string | null {
  if (choices.models.some((choice) => choice.id === model)) return null;
  return presetProblems.modelNotListed({ model: modelLabel(choices, model) });
}

export function effortsFor(choices: Choices, model: string, chosen: string): Choice[] {
  const known = choices.models.find((choice) => choice.id === model)?.efforts ?? [];
  if (known.length === 0) return choices.efforts;
  return choices.efforts.filter((effort) => known.includes(effort.id) || effort.id === chosen);
}

export function lineOf(preset: Preset, choices: Choices): string {
  return `${modelLabel(choices, preset.model)} · ${labelOf(choices.efforts, preset.effort)} · ${windowText(preset.contextWindow)}`;
}

export type PresetsState =
  | { state: "looking" }
  | { state: "seen"; presets: Preset[]; choices: Choices }
  | { state: "failed"; why: string };

export type PresetCalls = {
  list: () => Promise<unknown>;
  choices: () => Promise<unknown>;
  renew: () => Promise<unknown>;
  save: (preset: Preset) => Promise<unknown>;
  create: (name: string) => Promise<unknown>;
  duplicate: (id: string) => Promise<unknown>;
  reset: (id: string) => Promise<unknown>;
  remove: (id: string) => Promise<unknown>;
};

export const coreCalls: PresetCalls = {
  list: () => invoke("list_presets"),
  choices: () => invoke("preset_choices"),
  renew: () => invoke("renew_models"),
  save: (preset) => invoke("save_preset", { preset }),
  create: (name) => invoke("create_preset", { name }),
  duplicate: (id) => invoke("duplicate_preset", { id }),
  reset: (id) => invoke("reset_preset", { id }),
  remove: (id) => invoke("delete_preset", { id }),
};

export const strange = (): string => windowsAgentList.strangeCore();

export function why(error: unknown): string {
  if (typeof error === "string" && error.trim() !== "") return error;
  return windowsAgentList.noCore();
}

export type PresetActions = {
  save: (preset: Preset) => Promise<string | null>;
  create: () => Promise<Preset | string>;
  duplicate: (id: string) => Promise<Preset | string>;
  reset: (id: string) => Promise<string | null>;
  remove: (id: string) => Promise<string | null>;
};

const kept = new WeakMap<PresetCalls, PresetsState>();

export function keptPresets(calls: PresetCalls): PresetsState {
  return kept.get(calls) ?? { state: "looking" };
}

export function keepPresets(calls: PresetCalls, next: PresetsState): PresetsState {
  const before = kept.get(calls);
  if (next.state !== "seen") return next;
  if (before !== undefined && JSON.stringify(before) === JSON.stringify(next)) return before;
  kept.set(calls, next);
  return next;
}

export async function readPresets(calls: PresetCalls): Promise<PresetsState> {
  try {
    const [list, choices] = await Promise.all([calls.list(), calls.choices()]);
    const parsedList = parsePresets(list);
    const parsedChoices = parseChoices(choices);
    return parsedList && parsedChoices
      ? { state: "seen", presets: parsedList, choices: parsedChoices }
      : { state: "failed", why: strange() };
  } catch (error) {
    return { state: "failed", why: why(error) };
  }
}

export async function renewedChoices(renew: () => Promise<unknown>): Promise<Choices | null> {
  try {
    return parseChoices(await renew());
  } catch {
    // Sem a lista nova, a tela segue com a que já mostra.
    return null;
  }
}

export async function warmPresets(calls: PresetCalls = coreCalls): Promise<PresetsState> {
  return keepPresets(calls, await readPresets(calls));
}

export function afterFirstFrame(
  run: () => void,
  frame: (next: () => void) => void = (next) => void requestAnimationFrame(next),
  later: (next: () => void) => void = (next) => void setTimeout(next, 0),
): void {
  frame(() => later(run));
}

export function usePresets(calls: PresetCalls = coreCalls): {
  presets: PresetsState;
  actions: PresetActions;
} {
  const [presets, setShown] = useState<PresetsState>(() => keptPresets(calls));
  const setPresets = useCallback(
    (next: PresetsState | ((now: PresetsState) => PresetsState)) =>
      setShown((now) => keepPresets(calls, typeof next === "function" ? next(now) : next)),
    [calls],
  );

  const look = useCallback(async () => {
    setPresets(await readPresets(calls));
  }, [calls, setPresets]);

  useEffect(() => {
    let live = true;
    const first = window.setTimeout(() => {
      void look()
        .then(() => renewedChoices(calls.renew))
        .then((choices) => {
          if (!live || choices === null) return;
          setPresets((now) => (now.state === "seen" ? { ...now, choices } : now));
        });
    }, 0);
    return () => {
      live = false;
      window.clearTimeout(first);
    };
  }, [calls, look, setPresets]);

  const changeList = useCallback(
    async (run: () => Promise<unknown>): Promise<string | null> => {
      try {
        const list = parsePresets(await run());
        if (list === null) return strange();
        setPresets((now) => (now.state === "seen" ? { ...now, presets: list } : now));
        return null;
      } catch (error) {
        return why(error);
      }
    },
    [setPresets],
  );

  const makeOne = useCallback(
    async (run: () => Promise<unknown>): Promise<Preset | string> => {
      try {
        const made = parsePreset(await run());
        if (made === null) return strange();
        await look();
        return made;
      } catch (error) {
        return why(error);
      }
    },
    [look],
  );

  const actions: PresetActions = {
    save: (preset) => changeList(() => calls.save(preset)),
    create: () => makeOne(() => calls.create(presetsPage.newOne())),
    duplicate: (id) => makeOne(() => calls.duplicate(id)),
    reset: (id) => changeList(() => calls.reset(id)),
    remove: (id) => changeList(() => calls.remove(id)),
  };

  return { presets, actions };
}
