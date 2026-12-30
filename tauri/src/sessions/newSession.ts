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

export type PersonStep = "trustFolder" | "acceptBypass";

export type OpenOutcome =
  | { outcome: "started"; name: string; note: string | null }
  | { outcome: "needsPerson"; step: PersonStep; tried: boolean; command: string | null }
  | { outcome: "refused"; why: string };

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
      return {
        outcome: "started",
        name: value["name"],
        note: typeof value["note"] === "string" ? value["note"] : null,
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
  title: (computer: Computer) => `Novo agente no ${computerName(computer)}`,
  subtitle: "Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista.",
  preset: "Preset",
  startsWith: "Começa com",
  noConfirmation: "Age sem pedir confirmação",
  folder: "Pasta",
  standard: (path: string | null) => (path === null ? "Pasta padrão" : `Pasta padrão (${path})`),
  used: (computer: Computer) => `Já usadas no ${computerName(computer)}`,
  other: "Outra pasta…",
  path: "Caminho da pasta",
  noFolder: "Escolha uma pasta.",
  folderHint: (computer: Computer) =>
    computer === "mac" ? "/caminho/do/projeto" : "C:\\caminho\\do\\projeto",
  name: "Nome",
  nameHint: (suggested: string) => (suggested === "" ? "automático" : `automático (${suggested})`),
  message: "Mensagem inicial",
  messageNote: "Opcional. Vazia, o agente abre e espera.",
  cancel: "Cancelar",
  open: "Abrir",
  again: "Tentar de novo",
  opening: "Abrindo…",
  loading: "Lendo os presets…",
  copy: "Copiar o comando",
  opened: (name: string, computer: Computer, note: string | null = null) =>
    `O agente ${name} abriu em segundo plano no ${computerName(computer)}.${note === null ? "" : ` ${note}`}`,
} as const;

export function acceptWhy(step: PersonStep, computer: Computer): string {
  const name = computerName(computer);
  return step === "trustFolder"
    ? `O Claude Code ainda não conhece essa pasta no ${name}. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json). Só confie em pasta sua ou de quem você conhece.`
    : `Esse preset age sem pedir confirmação (⚡), e o Claude Code do ${name} ainda não teve o aviso desse modo aceito. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡.`;
}

export function acceptButton(step: PersonStep): string {
  return step === "trustFolder"
    ? "Confiar na pasta e abrir"
    : "Aceitar o modo sem confirmação e abrir";
}

export function acceptFailed(step: PersonStep, computer: Computer): string {
  const name = computerName(computer);
  const what = step === "trustFolder" ? "a pasta" : "o aviso";
  return `A Bridge tentou aceitar ${what} por você no ${name} e não conseguiu.`;
}

export function stepWhy(step: PersonStep, computer: Computer): string {
  const name = computerName(computer);
  return step === "trustFolder"
    ? `O Claude Code ainda não conhece essa pasta no ${name}. Ele só abre em segundo plano depois que você aceitar a pasta uma vez.`
    : `Esse preset age sem pedir confirmação (⚡), e o Claude Code do ${name} só abre assim em segundo plano depois que você aceitar o aviso dele uma vez, no terminal. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡.`;
}

export function copied(step: PersonStep): string {
  return step === "trustFolder"
    ? "Copiei o comando. Cole no PowerShell, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
    : "Copiei o comando. Cole no PowerShell, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente.";
}

export const notCopied =
  "Não consegui copiar. Selecione o comando acima, copie e cole no PowerShell.";

export function presetLabel(preset: Preset): string {
  return preset.skipPermissions ? `${preset.name}  ⚡` : preset.name;
}

export function startsWith(preset: Preset, choices: Choices): string {
  return `${modelLabel(choices, preset.model)} · esforço ${labelOf(choices.efforts, preset.effort)} · janela ${windowText(preset.contextWindow)}`;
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
  onOpened: (name: string, note: string | null) => void,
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
              : { ...now, presets: { state: "failed", why: strange } },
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
              setSheet((later) => ({ ...later, opening: false, problem: strange }));
              return;
            }
            setSheet((later) => afterOutcome(later, outcome));
            if (outcome.outcome === "started") onOpened(outcome.name, outcome.note);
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
        () => setSheet((now) => ({ ...now, note: notCopied })),
      );
    },
  };

  return { sheet, actions };
}
