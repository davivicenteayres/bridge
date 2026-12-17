import { invoke } from "@tauri-apps/api/core";
import { useCallback, useState } from "react";
import type { MacView } from "./macView.ts";

export type StartForm = {
  preset: string;
  project: string;
  name: string;
  nick: string;
  invite: string;
};

export const startTexts = {
  button: "＋ Sessão",
  title: "Nova sessão no Mac",
  lead: "Abre em segundo plano no Mac, com um preset que o Mac deixa abrir de fora.",
  preset: "Preset",
  project: "Projeto",
  name: "Nome",
  nameHint: "automático",
  nick: "Apelido no canal",
  nickHint: "o do convite",
  invite: "Convite do canal",
  inviteNote: "É a primeira coisa que a sessão lê. A Bridge não guarda o convite.",
  open: "Abrir",
  cancel: "Cancelar",
  noInvite: "Cole o convite do canal.",
  badName:
    "O nome usa só letras, números, ponto, hífen e sublinhado, até 64, e não começa com - nem com ponto.",
  badNick: "O apelido usa só letras minúsculas, números e hífen, até 32.",
  failed: "A Bridge não conseguiu pedir a sessão ao Mac.",
};

export function canStart(mac: MacView | null): boolean {
  return (
    mac !== null &&
    mac.link === "live" &&
    mac.starts.length > 0 &&
    (mac.settings?.projectFolders.length ?? 0) > 0
  );
}

export function firstForm(mac: MacView): StartForm {
  return {
    preset: mac.starts[0]?.id ?? "",
    project: mac.settings?.projectFolders[0]?.project ?? "",
    name: "",
    nick: "",
    invite: "",
  };
}

const namePattern = /^[A-Za-z0-9._-]{1,64}$/;
const nickPattern = /^[a-z0-9-]{1,32}$/;

export function formProblem(form: StartForm): string | null {
  const name = form.name.trim();
  if (name !== "" && (!namePattern.test(name) || name.startsWith("-") || name.startsWith(".")))
    return startTexts.badName;
  const nick = form.nick.trim();
  if (nick !== "" && !nickPattern.test(nick)) return startTexts.badNick;
  if (form.invite.trim() === "") return startTexts.noInvite;
  return null;
}

export function offered(mac: MacView, form: StartForm): boolean {
  return (
    mac.starts.some((preset) => preset.id === form.preset) &&
    (mac.settings?.projectFolders ?? []).some((kept) => kept.project === form.project)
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
        project: form.project,
        name: form.name.trim() === "" ? null : form.name.trim(),
        nick: form.nick.trim() === "" ? null : form.nick.trim(),
        pasted: form.invite,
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
