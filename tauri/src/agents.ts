import { sendMessage, type SendMessage } from "./sessions/message.ts";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { answerKey, changeWatcher, failedKey } from "./changes.ts";
import { roles, type Mood, type Role } from "./characters/characters.ts";
import { parseComputer, type Computer } from "./computer.ts";
import { running } from "./history/history.ts";
import { documentPage, lookWhileShown, type Page } from "./shell/looking.ts";
import { useRefresh } from "./shell/refresh.ts";
import { agentList, agentStates, windowsAgentList } from "./words/agents.ts";

export const shownValues = [
  "ready",
  "working",
  "waiting",
  "needsYou",
  "leftWaiting",
  "asleep",
  "stopped",
  "failed",
  "unknown",
] as const;

export type Shown = (typeof shownValues)[number];

export const upValues = ["running", "notYet", "failed", "unseen"] as const;

export type Up = (typeof upValues)[number];

export type EndAction = "stop" | "remove";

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
  endAction: EndAction | null;
  attachCommand: string | null;
  resumeCommand: string | null;
  opensTerminal: boolean;
  goesToTerminal: boolean;
  parked: string | null;
  runningSinceMs: number | null;
  role: Role | null;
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

function parseEnd(value: unknown): EndAction | null | undefined {
  if (value === null || value === undefined) return null;
  return value === "stop" || value === "remove" ? value : undefined;
}

function parseRole(value: unknown): Role | null | undefined {
  if (value === null || value === undefined) return null;
  return roles.find((role) => role === value) ?? undefined;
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
  const endAction = parseEnd(value["endAction"]);
  const parked = optionalText(value["parked"]);
  const runningSinceMs = optionalStamp(value["runningSinceMs"]);
  const shown = parseShown(value["shown"]);
  const role = parseRole(value["role"]);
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
  };
}

export function runningWords(seconds: number): string {
  return running(Math.max(0, Math.floor(seconds)));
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

export type Note = {
  text: string;
  problem: boolean;
  waits?: { shortId: string; seen: Up; stays: string | null };
};

const upStates: readonly Shown[] = ["ready", "working", "waiting", "needsYou", "stopped"];

function cameUp(line: AgentLine): boolean {
  if (line.shown === "failed") return false;
  return upStates.includes(line.shown) || line.runningSinceMs !== null;
}

export function stillTrue(note: Note | null, view: AgentsView): Note | null {
  if (!note?.waits || view.problem !== null) return note;
  const { shortId, seen, stays } = note.waits;
  const after = stays === null ? null : { text: stays, problem: false };
  const line = view.background.find((one) => one.shortId === shortId);
  if (!line) return seen === "unseen" ? note : after;
  return cameUp(line) ? after : note;
}

export function resumedNote(answer: unknown): Note {
  if (answer === null) return { text: windowsAgentList.resumed(), problem: false };
  return {
    text: typeof answer === "string" ? answer : windowsAgentList.strangeCore(),
    problem: true,
  };
}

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

export function moodOf(shown: Shown): Mood {
  switch (shown) {
    case "working":
    case "waiting":
      return "working";
    case "needsYou":
      return "needsYou";
    case "ready":
    case "leftWaiting":
    case "asleep":
    case "stopped":
    case "failed":
    case "unknown":
      return "resting";
  }
}

export function shownWords(shown: Shown): string {
  return agentStates[shown]();
}

export function shownHint(shown: Shown): string | undefined {
  if (shown === "leftWaiting") return agentStates.leftWaitingHint();
  return shown === "ready" ? agentStates.readyHint() : undefined;
}

export function shownTint(shown: Shown): "green" | "orange" | "red" | "gray" {
  switch (shown) {
    case "working":
      return "green";
    case "needsYou":
    case "leftWaiting":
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
  const agents = agentList.agents({ count: background });
  if (terminal > 0) return agentList.withTerminal({ agents, open: `${terminal}` });
  return background === 0 ? agentList.noAgents() : agents;
}

export type Tally = { name: string; agents: number };

export function agentsLine(here: Tally, away: Tally | null): string {
  const count = here.agents;
  return away
    ? agentList.agentsOnBoth({ count, here: here.name, others: `${away.agents}`, there: away.name })
    : agentList.agentsOn({ count, there: here.name });
}

function why(error: unknown): string {
  if (typeof error === "string" && error.trim() !== "") return error;
  return windowsAgentList.noCore();
}

export type Copy = { label: string; text: string };

export function copyChoices(line: AgentLine): Copy[] {
  const choices: (Copy | null)[] = [
    line.attachCommand ? { label: windowsAgentList.copyOpen(), text: line.attachCommand } : null,
    { label: agentList.copyFolder(), text: line.folder },
    line.sessionId ? { label: agentList.copyConversation(), text: line.sessionId } : null,
    line.resumeCommand ? { label: agentList.copyResume(), text: line.resumeCommand } : null,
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
      if (view) setNotice((note) => stillTrue(note, view));
      setAgents(
        view
          ? { state: "seen", view, now }
          : { state: "failed", why: windowsAgentList.strangeCore() },
      );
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
          return resumedNote(await invoke("resume_agent", { sessionId: line.sessionId }));
        });
    },
    terminal: (line) => {
      const shortId = line.shortId;
      if (shortId && line.opensTerminal)
        void act(line, async () => {
          const opened: unknown = await invoke("open_in_terminal", { shortId });
          return typeof opened === "string"
            ? { text: opened, problem: false }
            : { text: windowsAgentList.strangeCore(), problem: true };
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
            : { text: windowsAgentList.strangeCore(), problem: true };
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
                [line.id]: { text: windowsAgentList.strangeCore(), problem: true },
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
          (answer) =>
            setNotice(parseNote(answer) ?? { text: windowsAgentList.strangeCore(), problem: true }),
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
            [line.id]: { text: windowsAgentList.copied({ text: choice.text }), problem: false },
          })),
        () =>
          setNotes((now) => ({
            ...now,
            [line.id]: { text: windowsAgentList.notCopied(), problem: true },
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
