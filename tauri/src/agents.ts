import { sendMessage, type SendMessage } from "./sessions/message.ts";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { answerKey, changeWatcher, failedKey } from "./changes.ts";
import { roles, type Mood, type Role } from "./characters/characters.ts";
import { parseComputer, type Computer } from "./computer.ts";
import { documentPage, lookWhileShown, type Page } from "./shell/looking.ts";
import { useRefresh } from "./shell/refresh.ts";

export const shownValues = [
  "ready",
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
  canResume: boolean;
  endAction: string | null;
  attachCommand: string | null;
  resumeCommand: string | null;
  opensTerminal: boolean;
  goesToTerminal: boolean;
  parked: string | null;
  runningSinceMs: number | null;
  role: Role | null;
  seat: SeatLine | null;
};

export type SeatLine = {
  handle: string;
  channel: string;
  task: { id: string; title: string } | null;
  needsPerson: boolean;
  waiting: string | null;
};

export type AgentsView = {
  computer: Computer;
  background: AgentLine[];
  inTerminal: AgentLine[];
  problem: string | null;
};

export type AgentsState =
  | { state: "looking" }
  | { state: "seen"; view: AgentsView; now: number }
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

function optionalStamp(value: unknown): number | null | undefined {
  if (value === null || value === undefined) return null;
  return typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : undefined;
}

function parseShown(value: unknown): Shown | null {
  return shownValues.find((shown) => shown === value) ?? null;
}

function parseRole(value: unknown): Role | null | undefined {
  if (value === null || value === undefined) return null;
  return roles.find((role) => role === value) ?? undefined;
}

function parseTask(value: unknown): SeatLine["task"] | undefined {
  if (value === null || value === undefined) return null;
  if (!isRecord(value)) return undefined;
  const id = text(value["id"]);
  const title = text(value["title"]);
  return id === null || title === null ? undefined : { id, title };
}

export function parseSeat(value: unknown): SeatLine | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isRecord(value)) return undefined;
  const handle = text(value["handle"]);
  const channel = text(value["channel"]);
  const task = parseTask(value["task"]);
  const waiting = optionalText(value["waiting"]);
  const { needsPerson } = value;
  if (
    handle === null ||
    channel === null ||
    task === undefined ||
    waiting === undefined ||
    typeof needsPerson !== "boolean"
  ) {
    return undefined;
  }
  return { handle, channel, task, needsPerson, waiting };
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
  const resumeCommand = optionalText(value["resumeCommand"]);
  const endAction = optionalText(value["endAction"]);
  const parked = optionalText(value["parked"]);
  const runningSinceMs = optionalStamp(value["runningSinceMs"]);
  const shown = parseShown(value["shown"]);
  const role = parseRole(value["role"]);
  const seat = parseSeat(value["seat"]);
  const { inTerminal, canResume, opensTerminal, goesToTerminal } = value;
  if (
    id === null ||
    label === null ||
    folder === null ||
    folderName === null ||
    shortId === undefined ||
    sessionId === undefined ||
    attachCommand === undefined ||
    resumeCommand === undefined ||
    endAction === undefined ||
    parked === undefined ||
    runningSinceMs === undefined ||
    role === undefined ||
    seat === undefined ||
    shown === null ||
    typeof inTerminal !== "boolean" ||
    typeof canResume !== "boolean" ||
    typeof opensTerminal !== "boolean" ||
    typeof goesToTerminal !== "boolean"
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
    canResume,
    endAction,
    attachCommand,
    resumeCommand,
    opensTerminal,
    goesToTerminal,
    parked,
    runningSinceMs,
    role,
    seat,
  };
}

export const runningHint = "Há quanto tempo este agente está rodando";

export function runningWords(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  if (s < 60) return "agora";
  if (s < 3600) return `${Math.floor(s / 60)} min`;
  if (s < 86_400) {
    const minutes = Math.floor((s % 3600) / 60);
    const hours = Math.floor(s / 3600);
    return minutes === 0 ? `${hours} h` : `${hours} h ${minutes} min`;
  }
  return `${Math.floor(s / 86_400)} d ${Math.floor((s % 86_400) / 3600)} h`;
}

export function lookKey(answer: unknown, now: number): string {
  return `${Math.floor(now / 60_000)}:${answerKey(answer)}`;
}

export const notRunning = "–";

export function runningFor(line: AgentLine, now: number): string {
  return line.runningSinceMs === null
    ? notRunning
    : runningWords((now - line.runningSinceMs) / 1000);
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

export type Confirmation = { title: string; action: string; message: string };

export type Note = { text: string; problem: boolean };

export type Asking = { line: AgentLine; confirmation: Confirmation };

export function parseConfirmation(value: unknown): Confirmation | null {
  if (!isRecord(value)) return null;
  const title = text(value["title"]);
  const action = text(value["action"]);
  const message = text(value["message"]);
  if (title === null || action === null || message === null) return null;
  return { title, action, message };
}

export function parseNote(value: unknown): Note | null {
  if (!isRecord(value)) return null;
  const said = text(value["text"]);
  const { problem } = value;
  if (said === null || typeof problem !== "boolean") return null;
  return { text: said, problem };
}

export function lineMood(line: AgentLine): Mood {
  return line.seat?.needsPerson ? "needsYou" : moodOf(line.shown);
}

export function seatTitle(line: AgentLine): string | undefined {
  return line.seat ? `@${line.seat.handle} no canal ${line.seat.channel}` : undefined;
}

export function taskWords(seat: SeatLine): string {
  return seat.task ? seat.task.title : "sem tarefa";
}

export function moodOf(shown: Shown): Mood {
  switch (shown) {
    case "working":
    case "waiting":
      return "working";
    case "needsYou":
      return "needsYou";
    case "ready":
    case "asleep":
    case "stopped":
    case "failed":
    case "unknown":
      return "resting";
  }
}

export function shownWords(shown: Shown): string {
  switch (shown) {
    case "ready":
      return "pronto";
    case "working":
      return "trabalhando";
    case "waiting":
      return "esperando";
    case "needsYou":
      return "precisa de você";
    case "asleep":
      return "dormindo";
    case "stopped":
      return "parado";
    case "failed":
      return "falhou";
    case "unknown":
      return "sem estado";
  }
}

export function shownHint(shown: Shown): string | undefined {
  return shown === "ready" ? "Aberto, esperando a primeira mensagem." : undefined;
}

export function shownTint(shown: Shown): "green" | "orange" | "red" | "gray" {
  switch (shown) {
    case "working":
      return "green";
    case "needsYou":
      return "orange";
    case "failed":
      return "red";
    case "ready":
    case "waiting":
    case "asleep":
    case "stopped":
    case "unknown":
      return "gray";
  }
}

export function sessionCount(background: number, terminal: number): string {
  const sessions = background === 1 ? "1 agente" : `${background} agentes`;
  if (terminal > 0) return `${sessions} · ${terminal} num terminal`;
  return background === 0 ? "nenhum agente" : sessions;
}

export type Tally = { name: string; agents: number };

export function agentsLine(here: Tally, away: Tally | null): string {
  const first = `${here.agents} ${here.agents === 1 ? "agente" : "agentes"} no ${here.name}`;
  return away ? `${first}, ${away.agents} no ${away.name}.` : `${first}.`;
}

function why(error: unknown): string {
  if (typeof error === "string" && error.trim() !== "") return error;
  return "A Bridge não conseguiu falar com o núcleo. Feche e abra de novo.";
}

export type Copy = { label: string; text: string };

export function copyChoices(line: AgentLine): Copy[] {
  const choices: (Copy | null)[] = [
    line.attachCommand ? { label: "Copiar comando de abrir", text: line.attachCommand } : null,
    { label: "Copiar a pasta", text: line.folder },
    line.sessionId ? { label: "Copiar o id da conversa", text: line.sessionId } : null,
    line.resumeCommand ? { label: "Copiar comando de retomar", text: line.resumeCommand } : null,
  ];
  return choices.filter((choice): choice is Copy => choice !== null);
}

export type AgentActions = {
  resume: (line: AgentLine) => void;
  copy: (line: AgentLine, choice: Copy) => void;
  terminal: (line: AgentLine) => void;
  goToTerminal: (line: AgentLine) => void;
  end: (line: AgentLine) => void;
  send?: SendMessage;
  confirm: () => void;
  cancel: () => void;
};

export type LineNotes = Record<string, Note | undefined>;

const unknownAnswer = "O núcleo respondeu num formato que a tela não conhece.";

export function useAgents(
  every = 10_000,
  page: Page = documentPage,
): {
  agents: AgentsState;
  busy: ReadonlySet<string>;
  notes: LineNotes;
  asking: Asking | null;
  notice: Note | null;
  actions: AgentActions;
  announce: (note: Note) => void;
} {
  const [agents, setAgents] = useState<AgentsState>({ state: "looking" });
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [notes, setNotes] = useState<LineNotes>({});
  const [asking, setAsking] = useState<Asking | null>(null);
  const [notice, setNotice] = useState<Note | null>(null);

  const changed = useRef(changeWatcher());

  const look = useCallback(async () => {
    try {
      const answer: unknown = await invoke("list_agents");
      const now = Date.now();
      if (!changed.current(lookKey(answer, now))) return;
      const view = parseAgents(answer);
      setAgents(view ? { state: "seen", view, now } : { state: "failed", why: unknownAnswer });
    } catch (error) {
      const failed = why(error);
      if (!changed.current(`${failedKey}:${failed}`)) return;
      setAgents({ state: "failed", why: failed });
    }
  }, []);

  useEffect(() => lookWhileShown(() => void look(), page, every), [look, page, every]);

  const refresh = useRefresh();
  useEffect(() => refresh.join(look), [refresh, look]);

  const act = useCallback(
    async (line: AgentLine, run: () => Promise<Note>) => {
      setBusy((now) => new Set(now).add(line.id));
      try {
        const note = await run();
        setNotes((now) => ({ ...now, [line.id]: note }));
      } catch (error) {
        setNotes((now) => ({
          ...now,
          [line.id]: { text: why(error), problem: true },
        }));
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
    send: sendMessage,
    resume: (line) => {
      if (line.sessionId)
        void act(line, async () => {
          await invoke("resume_agent", { sessionId: line.sessionId });
          return { text: "Retomado.", problem: false };
        });
    },
    terminal: (line) => {
      const shortId = line.shortId;
      if (shortId && line.opensTerminal)
        void act(line, async () => {
          const opened: unknown = await invoke("open_in_terminal", { shortId });
          return typeof opened === "string"
            ? { text: opened, problem: false }
            : { text: unknownAnswer, problem: true };
        });
    },
    goToTerminal: (line) => {
      const sessionId = line.sessionId;
      if (sessionId && line.goesToTerminal)
        void act(line, async () => {
          const brought: unknown = await invoke("go_to_terminal", {
            sessionId,
          });
          return typeof brought === "string"
            ? { text: brought, problem: false }
            : { text: unknownAnswer, problem: true };
        });
    },
    end: (line) => {
      const shortId = line.shortId;
      if (!shortId || !line.endAction) return;
      setBusy((now) => new Set(now).add(line.id));
      invoke("end_confirmation", { shortId })
        .then(
          (answer) => {
            const confirmation = parseConfirmation(answer);
            if (confirmation) setAsking({ line, confirmation });
            else
              setNotes((now) => ({
                ...now,
                [line.id]: { text: unknownAnswer, problem: true },
              }));
          },
          (error: unknown) =>
            setNotes((now) => ({
              ...now,
              [line.id]: { text: why(error), problem: true },
            })),
        )
        .finally(() =>
          setBusy((now) => {
            const next = new Set(now);
            next.delete(line.id);
            return next;
          }),
        );
    },
    confirm: () => {
      const line = asking?.line;
      setAsking(null);
      if (!line?.shortId) return;
      const shortId = line.shortId;
      setNotice(null);
      setBusy((now) => new Set(now).add(line.id));
      invoke("end_agent", { shortId })
        .then(
          (answer) => setNotice(parseNote(answer) ?? { text: unknownAnswer, problem: true }),
          (error: unknown) => setNotice({ text: why(error), problem: true }),
        )
        .finally(() => {
          setBusy((now) => {
            const next = new Set(now);
            next.delete(line.id);
            return next;
          });
          void look();
        });
    },
    cancel: () => setAsking(null),
    copy: (line, choice) => {
      navigator.clipboard.writeText(choice.text).then(
        () =>
          setNotes((now) => ({
            ...now,
            [line.id]: { text: `Copiado: ${choice.text}`, problem: false },
          })),
        () =>
          setNotes((now) => ({
            ...now,
            [line.id]: { text: "Não consegui copiar.", problem: true },
          })),
      );
    },
  };

  const announce = useCallback(
    (note: Note) => {
      setNotice(note);
      void look();
    },
    [look],
  );

  return { agents, busy, notes, asking, notice, actions, announce };
}
