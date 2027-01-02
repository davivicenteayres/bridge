import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { computerName, type Computer } from "../computer.ts";
import {
  coreCalls,
  labelOf,
  modelLabel,
  parseChoices,
  parsePresets,
  renewedChoices,
  strange,
  why,
  windowText,
  type Choices,
  type Preset,
} from "../presets/presets.ts";
import { upValues, type Up } from "../agents.ts";
import { agentList } from "../words/agents.ts";
import { afterOpening, claudeAsks, newAgent, newAgentOnWindows } from "../words/opening.ts";

export type PersonStep = "trustFolder" | "acceptBypass";

export type OpenOutcome =
  | { outcome: "started"; name: string; note: string | null; shortId: string; seen: Up }
  | { outcome: "needsPerson"; step: PersonStep; tried: boolean; command: string | null }
  | { outcome: "refused"; why: string };

export type Started = Extract<OpenOutcome, { outcome: "started" }>;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseStep(value: unknown): PersonStep | null {
  return value === "trustFolder" || value === "acceptBypass" ? value : null;
}

export function parseOutcome(value: unknown): OpenOutcome | null {
  if (!isRecord(value)) return null;
  switch (value["outcome"]) {
    case "started":
      if (typeof value["name"] !== "string") return null;
      if (typeof (value["note"] ?? "") !== "string") return null;
      if (typeof value["shortId"] !== "string") return null;
      const seen = upValues.find((one) => one === value["seen"]);
      if (!seen) return null;
      return {
        outcome: "started",
        name: value["name"],
        note: typeof value["note"] === "string" ? value["note"] : null,
        shortId: value["shortId"],
        seen,
      };
    case "refused":
      return typeof value["why"] === "string" ? { outcome: "refused", why: value["why"] } : null;
    case "needsPerson": {
      const step = parseStep(value["step"]);
      const tried = value["tried"];
      const command = value["command"];
      if (step === null || typeof tried !== "boolean") return null;
      if (command !== null && typeof command !== "string") return null;
      return { outcome: "needsPerson", step, tried, command };
    }
    default:
      return null;
  }
}

export const sheetTexts = {
  get subtitle() {
    return newAgent.about();
  },
  get preset() {
    return newAgent.preset();
  },
  get startsWith() {
    return newAgent.startsWith();
  },
  get noConfirmation() {
    return newAgent.noConfirmation();
  },
  get folder() {
    return newAgent.folder();
  },
  get other() {
    return newAgent.other();
  },
  get path() {
    return newAgent.path();
  },
  get noFolder() {
    return newAgent.noFolder();
  },
  get name() {
    return newAgent.name();
  },
  get message() {
    return newAgent.message();
  },
  get messageNote() {
    return newAgent.messageNote();
  },
  get cancel() {
    return agentList.cancel();
  },
  get open() {
    return newAgent.open();
  },
  get again() {
    return newAgent.again();
  },
  get opening() {
    return newAgentOnWindows.opening();
  },
  get loading() {
    return newAgentOnWindows.loading();
  },
  get copy() {
    return newAgentOnWindows.copy();
  },
  title: (computer: Computer) => newAgent.title({ there: computerName(computer) }),
  standard: (path: string | null) =>
    path === null ? newAgent.standard() : newAgent.standardAt({ path }),
  used: (computer: Computer) => newAgent.used({ there: computerName(computer) }),
  folderHint: (computer: Computer) =>
    computer === "mac" ? newAgent.pathOnMac() : newAgent.pathOnWindows(),
  nameHint: (suggested: string) =>
    suggested === "" ? newAgent.automatic() : newAgent.automaticAs({ name: suggested }),
  opened: (name: string, computer: Computer, note: string | null = null, seen: Up = "running") => {
    const named = { name, there: computerName(computer) };
    const says: Record<Up, () => string> = {
      running: () => newAgentOnWindows.opened(named),
      notYet: () => afterOpening.notYet(named),
      failed: () => afterOpening.failed(named),
      unseen: () => afterOpening.unseen(named),
    };
    const opened = says[seen]();
    return note === null ? opened : `${opened} ${note}`;
  },
};

export function acceptWhy(step: PersonStep, computer: Computer): string {
  const there = computerName(computer);
  return step === "trustFolder" ? claudeAsks.trustWhy({ there }) : claudeAsks.bypassWhy({ there });
}

export function acceptButton(step: PersonStep): string {
  return step === "trustFolder" ? claudeAsks.trustButton() : claudeAsks.bypassButton();
}

export function acceptFailed(step: PersonStep, computer: Computer): string {
  const there = computerName(computer);
  return step === "trustFolder"
    ? claudeAsks.trustFailed({ there })
    : claudeAsks.bypassFailed({ there });
}

export function stepWhy(step: PersonStep, computer: Computer): string {
  const there = computerName(computer);
  return step === "trustFolder"
    ? claudeAsks.trustByHand({ there })
    : claudeAsks.bypassByHand({ there });
}

export function copied(step: PersonStep): string {
  return step === "trustFolder"
    ? newAgentOnWindows.trustCopied()
    : newAgentOnWindows.bypassCopied();
}

export function presetLabel(preset: Preset): string {
  return preset.skipPermissions ? `${preset.name}  ⚡` : preset.name;
}

export function startsWith(preset: Preset, choices: Choices): string {
  return newAgent.startsWithLine({
    model: modelLabel(choices, preset.model),
    effort: labelOf(choices.efforts, preset.effort),
    window: windowText(preset.contextWindow),
  });
}

export function firstPreset(presets: Preset[]): string {
  return (presets.find((preset) => preset.id === "builder") ?? presets[0])?.id ?? "";
}

export type Ask = { step: PersonStep; tried: boolean; command: string | null };

export type FolderChoices = { standard: string | null; used: string[]; problem: string | null };

export type Place = { kind: "standard" } | { kind: "used"; path: string } | { kind: "other" };

export function parseFolders(value: unknown): FolderChoices | null {
  if (!isRecord(value)) return null;
  const { standard, used, problem } = value;
  if (standard !== null && typeof standard !== "string") return null;
  if (problem !== null && typeof problem !== "string") return null;
  if (!Array.isArray(used) || !used.every((path): path is string => typeof path === "string"))
    return null;
  return { standard, used, problem };
}

export function placeWord(place: Place): string {
  return place.kind === "used" ? `used:${place.path}` : place.kind;
}

export function placeOf(word: string): Place {
  if (word.startsWith("used:")) return { kind: "used", path: word.slice("used:".length) };
  return word === "other" ? { kind: "other" } : { kind: "standard" };
}

export function withoutTrust(sheet: Sheet): Sheet {
  return {
    ...sheet,
    accepting: sheet.accepting.filter((step) => step !== "trustFolder"),
    ask: sheet.ask?.step === "trustFolder" ? null : sheet.ask,
    note: null,
    problem: null,
  };
}

export type Sheet = {
  presets:
    | { state: "reading" }
    | { state: "read"; list: Preset[]; choices: Choices }
    | { state: "failed"; why: string };
  presetId: string;
  place: Place;
  folders: FolderChoices | null;
  folder: string;
  name: string;
  message: string;
  suggested: string;
  accepting: PersonStep[];
  opening: boolean;
  ask: Ask | null;
  note: string | null;
  problem: string | null;
};

export const emptySheet: Sheet = {
  presets: { state: "reading" },
  presetId: "",
  place: { kind: "standard" },
  folders: null,
  folder: "",
  name: "",
  message: "",
  suggested: "",
  accepting: [],
  opening: false,
  ask: null,
  note: null,
  problem: null,
};

export function afterOutcome(sheet: Sheet, outcome: OpenOutcome): Sheet {
  const base = { ...sheet, opening: false };
  switch (outcome.outcome) {
    case "started":
      return { ...base, ask: null, note: null, problem: null };
    case "refused":
      return { ...base, ask: null, note: null, problem: outcome.why };
    case "needsPerson":
      return {
        ...base,
        ask: { step: outcome.step, tried: outcome.tried, command: outcome.command },
        note: sheet.ask?.step === outcome.step ? sheet.note : null,
        problem: null,
      };
  }
}

export function accepted(sheet: Sheet, step: PersonStep): Sheet {
  return sheet.accepting.includes(step)
    ? sheet
    : { ...sheet, accepting: [...sheet.accepting, step] };
}

export type SheetCalls = {
  presets: () => Promise<unknown>;
  choices: () => Promise<unknown>;
  renew: () => Promise<unknown>;
  folders: () => Promise<unknown>;
  suggest: (presetId: string) => Promise<unknown>;
  open: (ask: {
    presetId: string;
    standard: boolean;
    folder: string;
    name: string;
    message: string;
    accepting: PersonStep[];
  }) => Promise<unknown>;
  copy: (text: string) => Promise<void>;
};

export const sheetCalls: SheetCalls = {
  presets: coreCalls.list,
  choices: coreCalls.choices,
  renew: coreCalls.renew,
  folders: () => invoke("folder_choices"),
  suggest: (presetId) => invoke("new_session_name", { presetId }),
  open: (ask) => invoke("open_session", { ask }),
  copy: (text) => navigator.clipboard.writeText(text),
};

export type SheetActions = {
  choose: (presetId: string) => void;
  put: (place: Place) => void;
  type: (field: "folder" | "name" | "message", value: string) => void;
  open: () => void;
  accept: (step: PersonStep) => void;
  copy: () => void;
};

export function useNewSession(
  onOpened: (opened: Started) => void,
  calls: SheetCalls = sheetCalls,
): { sheet: Sheet; actions: SheetActions } {
  const [sheet, setSheet] = useState<Sheet>(emptySheet);

  useEffect(() => {
    let live = true;
    Promise.all([calls.presets(), calls.choices()])
      .then(
        ([list, choices]) => {
          if (!live) return;
          const presets = parsePresets(list);
          const parsed = parseChoices(choices);
          setSheet((now) =>
            presets && parsed
              ? {
                  ...now,
                  presets: { state: "read", list: presets, choices: parsed },
                  presetId: firstPreset(presets),
                }
              : { ...now, presets: { state: "failed", why: strange() } },
          );
        },
        (error: unknown) => {
          if (live) setSheet((now) => ({ ...now, presets: { state: "failed", why: why(error) } }));
        },
      )
      .then(() => renewedChoices(calls.renew))
      .then((renewed) => {
        if (!live || renewed === null) return;
        setSheet((now) =>
          now.presets.state === "read"
            ? { ...now, presets: { ...now.presets, choices: renewed } }
            : now,
        );
      });
    return () => {
      live = false;
    };
  }, [calls]);

  useEffect(() => {
    let live = true;
    calls.folders().then(
      (answer) => {
        if (live) setSheet((now) => ({ ...now, folders: parseFolders(answer) }));
      },
      () => {
        // Sem a lista, a folha segue com a pasta padrão e com o caminho digitado.
      },
    );
    return () => {
      live = false;
    };
  }, [calls]);

  const { presetId } = sheet;
  useEffect(() => {
    if (presetId === "") return;
    let live = true;
    const wait = window.setTimeout(() => {
      calls.suggest(presetId).then(
        (answer) => {
          if (live)
            setSheet((now) => ({ ...now, suggested: typeof answer === "string" ? answer : "" }));
        },
        () => {
          if (live) setSheet((now) => ({ ...now, suggested: "" }));
        },
      );
    }, 300);
    return () => {
      live = false;
      window.clearTimeout(wait);
    };
  }, [calls, presetId]);

  const run = useCallback(
    (now: Sheet) => {
      if (now.place.kind === "other" && now.folder.trim() === "") {
        setSheet({ ...now, ask: null, problem: sheetTexts.noFolder });
        return;
      }
      setSheet({ ...now, opening: true, problem: null });
      calls
        .open({
          presetId: now.presetId,
          standard: now.place.kind === "standard",
          folder: now.place.kind === "used" ? now.place.path : now.folder,
          name: now.name,
          message: now.message,
          accepting: now.accepting,
        })
        .then(
          (answer) => {
            const outcome = parseOutcome(answer);
            if (outcome === null) {
              setSheet((later) => ({ ...later, opening: false, problem: strange() }));
              return;
            }
            setSheet((later) => afterOutcome(later, outcome));
            if (outcome.outcome === "started") onOpened(outcome);
          },
          (error: unknown) =>
            setSheet((later) => ({ ...later, opening: false, problem: why(error) })),
        );
    },
    [calls, onOpened],
  );

  const actions: SheetActions = {
    choose: (id) => setSheet((now) => ({ ...now, presetId: id })),
    put: (place) => setSheet((now) => ({ ...withoutTrust(now), place })),
    type: (field, value) =>
      setSheet((now) => ({ ...(field === "folder" ? withoutTrust(now) : now), [field]: value })),
    open: () => run(sheet),
    accept: (step) => run(accepted(sheet, step)),
    copy: () => {
      const command = sheet.ask?.command;
      const step = sheet.ask?.step;
      if (!command || !step) return;
      calls.copy(command).then(
        () => setSheet((now) => ({ ...now, note: copied(step) })),
        () => setSheet((now) => ({ ...now, note: newAgentOnWindows.notCopied() })),
      );
    },
  };

  return { sheet, actions };
}
