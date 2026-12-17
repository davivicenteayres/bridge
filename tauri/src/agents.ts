import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { Mood } from "./characters/characters.ts";
import { parseComputer, type Computer } from "./computer.ts";

export const shownValues = [
  "working",
  "waiting",
  "needsYou",
  "asleep",
  "stopped",
  "failed",
  "unknown",
] as const;

export type Shown = (typeof shownValues)[number];

export type AgentLine = {
  id: string;
  label: string;
  folder: string;
  folderName: string;
  shortId: string | null;
  sessionId: string | null;
  shown: Shown;
  inTerminal: boolean;
  canStop: boolean;
  canResume: boolean;
  attachCommand: string | null;
};

export type AgentsView = {
  computer: Computer;
  background: AgentLine[];
  inTerminal: AgentLine[];
  problem: string | null;
};

export type AgentsState =
  | { state: "looking" }
  | { state: "seen"; view: AgentsView }
  | { state: "failed"; why: string };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function text(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function optionalText(value: unknown): string | null | undefined {
  if (value === null || value === undefined) return null;
  return typeof value === "string" ? value : undefined;
}

function parseShown(value: unknown): Shown | null {
  return shownValues.find((shown) => shown === value) ?? null;
}

export function parseLine(value: unknown): AgentLine | null {
  if (!isRecord(value)) return null;
  const id = text(value["id"]);
  const label = text(value["label"]);
  const folder = text(value["folder"]);
  const folderName = text(value["folderName"]);
  const shortId = optionalText(value["shortId"]);
  const sessionId = optionalText(value["sessionId"]);
  const attachCommand = optionalText(value["attachCommand"]);
  const shown = parseShown(value["shown"]);
  const { inTerminal, canStop, canResume } = value;
  if (
    id === null ||
    label === null ||
    folder === null ||
    folderName === null ||
    shortId === undefined ||
    sessionId === undefined ||
    attachCommand === undefined ||
    shown === null ||
    typeof inTerminal !== "boolean" ||
    typeof canStop !== "boolean" ||
    typeof canResume !== "boolean"
  ) {
    return null;
  }
  return {
    id,
    label,
    folder,
    folderName,
    shortId,
    sessionId,
    shown,
    inTerminal,
    canStop,
    canResume,
    attachCommand,
  };
}

function parseLines(value: unknown): AgentLine[] | null {
  if (!Array.isArray(value)) return null;
  const lines = value.map(parseLine);
  return lines.every((line) => line !== null) ? lines.filter((line) => line !== null) : null;
}

export function parseAgents(value: unknown): AgentsView | null {
  if (!isRecord(value)) return null;
  const computer = parseComputer(value["computer"]);
  const background = parseLines(value["background"]);
  const inTerminal = parseLines(value["inTerminal"]);
  const problem = optionalText(value["problem"]);
  if (computer === null || background === null || inTerminal === null || problem === undefined)
    return null;
  return { computer, background, inTerminal, problem };
}

export function moodOf(shown: Shown): Mood {
  switch (shown) {
    case "working":
    case "waiting":
      return "working";
    case "needsYou":
      return "needsYou";
    case "asleep":
    case "stopped":
    case "failed":
    case "unknown":
      return "resting";
  }
}

export function shownWords(shown: Shown): string {
  switch (shown) {
    case "working":
      return "trabalhando";
    case "waiting":
      return "esperando";
    case "needsYou":
      return "precisa de você";
    case "asleep":
      return "dormindo";
    case "stopped":
      return "parada";
    case "failed":
      return "falhou";
    case "unknown":
      return "sem estado";
  }
}

export function shownTint(shown: Shown): "green" | "orange" | "red" | "gray" {
  switch (shown) {
    case "working":
      return "green";
    case "needsYou":
      return "orange";
    case "failed":
      return "red";
    case "waiting":
    case "asleep":
    case "stopped":
    case "unknown":
      return "gray";
  }
}

export function sessionsLine(view: AgentsView): string {
  const background = view.background.length;
  const terminal = view.inTerminal.length;
  if (background === 0 && terminal === 0) return "Nenhuma sessão aqui.";
  const parts = [];
  if (background > 0)
    parts.push(
      background === 1 ? "1 sessão em segundo plano" : `${background} sessões em segundo plano`,
    );
  if (terminal > 0) parts.push(`${terminal} no terminal`);
  return `${parts.join(" · ")}.`;
}

function why(error: unknown): string {
  if (typeof error === "string" && error.trim() !== "") return error;
  return "A Bridge não conseguiu falar com o núcleo. Feche e abra de novo.";
}

export type AgentActions = {
  stop: (line: AgentLine) => void;
  resume: (line: AgentLine) => void;
  copy: (line: AgentLine) => void;
};

export type LineNotes = Record<string, { text: string; problem: boolean } | undefined>;

export function useAgents(every = 10_000): {
  agents: AgentsState;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  actions: AgentActions;
} {
  const [agents, setAgents] = useState<AgentsState>({ state: "looking" });
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [notes, setNotes] = useState<LineNotes>({});

  const look = useCallback(async () => {
    try {
      const view = parseAgents(await invoke("list_agents"));
      setAgents(
        view
          ? { state: "seen", view }
          : { state: "failed", why: "O núcleo respondeu num formato que a tela não conhece." },
      );
    } catch (error) {
      setAgents({ state: "failed", why: why(error) });
    }
  }, []);

  useEffect(() => {
    const first = window.setTimeout(() => void look(), 0);
    const timer = window.setInterval(() => void look(), every);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(timer);
    };
  }, [look, every]);

  const act = useCallback(
    async (line: AgentLine, run: () => Promise<unknown>, done: string) => {
      setBusy((now) => new Set(now).add(line.id));
      try {
        await run();
        setNotes((now) => ({ ...now, [line.id]: { text: done, problem: false } }));
      } catch (error) {
        setNotes((now) => ({ ...now, [line.id]: { text: why(error), problem: true } }));
      } finally {
        setBusy((now) => {
          const next = new Set(now);
          next.delete(line.id);
          return next;
        });
        await look();
      }
    },
    [look],
  );

  const actions: AgentActions = {
    stop: (line) => {
      if (line.shortId)
        void act(line, () => invoke("stop_agent", { shortId: line.shortId }), "Parada.");
    },
    resume: (line) => {
      if (line.sessionId)
        void act(line, () => invoke("resume_agent", { sessionId: line.sessionId }), "Retomada.");
    },
    copy: (line) => {
      const command = line.attachCommand;
      if (!command) return;
      navigator.clipboard.writeText(command).then(
        () =>
          setNotes((now) => ({
            ...now,
            [line.id]: { text: `Copiado: ${command}`, problem: false },
          })),
        () =>
          setNotes((now) => ({
            ...now,
            [line.id]: { text: "Não consegui copiar o comando.", problem: true },
          })),
      );
    },
  };

  return { agents, busy, notes, actions };
}
