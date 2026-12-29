import { invoke } from "@tauri-apps/api/core";
import { useCallback, useState } from "react";
import type { MacView } from "./macView.ts";

export type StartForm = {
  preset: string;
  project: string;
  name: string;
  message: string;
};

export const startTexts = {
  button: "Agente",
  title: "Novo agente no Mac",
  lead: "Abre em segundo plano no Mac, com um preset que o Mac deixa abrir de fora.",
  preset: "Preset",
  project: "Pasta",
  standard: (folder: string) => `Pasta padrão (${folder})`,
  name: "Nome",
  nameHint: "automático",
  message: "Mensagem inicial",
  messageNote: "Opcional. Vazia, o agente abre e espera.",
  open: "Abrir",
  cancel: "Cancelar",
  badName:
    "O nome usa só letras, números, ponto, hífen e sublinhado, até 64, e não começa com - nem com ponto.",
  failed: "A Bridge não conseguiu pedir o agente ao Mac.",
};

export function canStart(mac: MacView | null): boolean {
  return (
    mac !== null &&
    mac.link === "live" &&
    mac.starts.length > 0 &&
    ((mac.settings?.projectFolders.length ?? 0) > 0 ||
      (mac.settings?.defaultFolder ?? null) !== null)
  );
}

export function firstForm(mac: MacView): StartForm {
  return {
    preset: mac.starts[0]?.id ?? "",
    project: mac.settings?.defaultFolder ? "" : (mac.settings?.projectFolders[0]?.project ?? ""),
    name: "",
    message: "",
  };
}

const namePattern = /^[A-Za-z0-9._-]{1,64}$/;

export function formProblem(form: StartForm): string | null {
  const name = form.name.trim();
  if (name !== "" && (!namePattern.test(name) || name.startsWith("-") || name.startsWith(".")))
    return startTexts.badName;
  return null;
}

export function offered(mac: MacView, form: StartForm): boolean {
  return (
    mac.starts.some((preset) => preset.id === form.preset) &&
    (form.project === ""
      ? (mac.settings?.defaultFolder ?? null) !== null
      : (mac.settings?.projectFolders ?? []).some((kept) => kept.project === form.project))
  );
}

export type StartAnswer = { opened: boolean; note: string };

export type StartSource = { start: (form: StartForm) => Promise<StartAnswer> };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isAnswer(value: unknown): value is StartAnswer {
  return (
    isRecord(value) && typeof value["opened"] === "boolean" && typeof value["note"] === "string"
  );
}

export const coreStart: StartSource = {
  start: async (form) => {
    const answer: unknown = await invoke("mac_start", {
      asked: {
        preset: form.preset,
        project: form.project === "" ? null : form.project,
        name: form.name.trim() === "" ? null : form.name.trim(),
        message: form.message.trim() === "" ? null : form.message.trim(),
      },
    });
    if (!isAnswer(answer)) throw new Error(startTexts.failed);
    return answer;
  },
};

export type StartOutcome = { sheet: boolean; problem: string | null; note: string | null };

export async function startOutcome(form: StartForm, source: StartSource): Promise<StartOutcome> {
  const problem = formProblem(form);
  if (problem !== null) return { sheet: true, problem, note: null };
  try {
    const answer = await source.start(form);
    return answer.opened
      ? { sheet: false, problem: null, note: answer.note }
      : { sheet: true, problem: answer.note, note: null };
  } catch (error: unknown) {
    const why = error instanceof Error && error.message ? error.message : startTexts.failed;
    return { sheet: true, problem: why, note: null };
  }
}

export type MacStarting = {
  sheet: boolean;
  opening: boolean;
  problem: string | null;
  note: string | null;
  open: () => void;
  close: () => void;
  send: (form: StartForm) => void;
};

export function useMacStart(source: StartSource = coreStart): MacStarting {
  const [sheet, setSheet] = useState(false);
  const [opening, setOpening] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const open = useCallback(() => {
    setProblem(null);
    setSheet(true);
  }, []);
  return {
    sheet,
    opening,
    problem,
    note,
    open,
    close: () => {
      if (!opening) setSheet(false);
    },
    send: (form) => {
      if (opening) return;
      setOpening(true);
      setProblem(null);
      void startOutcome(form, source).then((outcome) => {
        setOpening(false);
        setSheet(outcome.sheet);
        setProblem(outcome.problem);
        if (outcome.note !== null) setNote(outcome.note);
      });
    },
  };
}
