import { Channel, invoke } from "@tauri-apps/api/core";
import { dayEnd, modeStep } from "../words/pausing.ts";
import { pausing } from "../words/computers.ts";

export type WindowsMode = {
  free: boolean;
  parked: number;
  problem: string | null;
  turnWaitMinutes: number;
};

export const stepValues = [
  "listSessions",
  "waitTurns",
  "stopSessions",
  "stopSupervisor",
  "resumeSessions",
] as const;

export type Step = (typeof stepValues)[number];

const stepTitles: Record<Step, () => string> = {
  listSessions: modeStep.list,
  waitTurns: modeStep.wait,
  stopSessions: modeStep.stop,
  stopSupervisor: modeStep.free,
  resumeSessions: modeStep.resume,
};

export const stateValues = ["running", "done", "skipped", "warning", "failed"] as const;

export type StepIs = (typeof stateValues)[number];

export type StepState = { is: StepIs; text: string | null };

export type ModeEvent =
  | { kind: "plan"; steps: Step[] }
  | { kind: "step"; step: Step; state: StepState }
  | { kind: "output"; step: Step; text: string }
  | { kind: "waiting"; step: Step; text: string }
  | { kind: "stillWorking"; text: string; sessionIds: string[] }
  | { kind: "finished"; ok: boolean; message: string };

export type Target = "free" | "freeNow" | "stopAnyway" | "code";

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isStep(value: unknown): value is Step {
  return typeof value === "string" && (stepValues as readonly string[]).includes(value);
}

function isStepIs(value: unknown): value is StepIs {
  return typeof value === "string" && (stateValues as readonly string[]).includes(value);
}

function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0;
}

export function parseMode(value: unknown): WindowsMode | null {
  if (!isRecord(value)) return null;
  const { free, parked, problem, turnWaitMinutes } = value;
  if (typeof free !== "boolean" || !isCount(parked) || !isCount(turnWaitMinutes)) return null;
  if (problem !== null && typeof problem !== "string") return null;
  return { free, parked, problem, turnWaitMinutes };
}

export function parseEvent(value: unknown): ModeEvent | null {
  if (!isRecord(value)) return null;
  switch (value["kind"]) {
    case "plan": {
      const steps = value["steps"];
      return Array.isArray(steps) && steps.every(isStep) ? { kind: "plan", steps } : null;
    }
    case "step": {
      const { step, state } = value;
      if (!isStep(step) || !isRecord(state) || !isStepIs(state["is"])) return null;
      const text = state["text"] ?? null;
      if (text !== null && typeof text !== "string") return null;
      return { kind: "step", step, state: { is: state["is"], text } };
    }
    case "output": {
      const { step, text } = value;
      return isStep(step) && typeof text === "string" ? { kind: "output", step, text } : null;
    }
    case "waiting": {
      const { step, text } = value;
      return isStep(step) && typeof text === "string" ? { kind: "waiting", step, text } : null;
    }
    case "stillWorking": {
      const { text, sessionIds } = value;
      if (typeof text !== "string" || !Array.isArray(sessionIds)) return null;
      if (!sessionIds.every((id) => typeof id === "string")) return null;
      return { kind: "stillWorking", text, sessionIds };
    }
    case "finished": {
      const { ok, message } = value;
      return typeof ok === "boolean" && typeof message === "string"
        ? { kind: "finished", ok, message }
        : null;
    }
    default:
      return null;
  }
}

export type Line = {
  step: Step;
  title: string;
  state: StepState | null;
  outputs: string[];
  waiting: string | null;
};

export type Progress = {
  lines: Line[];
  finished: { ok: boolean; message: string } | null;
  knowing: string[] | null;
};

export const startProgress: Progress = { lines: [], finished: null, knowing: null };

export function advance(progress: Progress, event: ModeEvent): Progress {
  switch (event.kind) {
    case "plan":
      return {
        lines: event.steps.map((step) => ({
          step,
          title: stepTitles[step](),
          state: null,
          outputs: [],
          waiting: null,
        })),
        finished: null,
        knowing: null,
      };
    case "step":
      return {
        ...progress,
        lines: progress.lines.map((line) =>
          line.step === event.step
            ? {
                ...line,
                state: event.state,
                waiting: event.state.is === "running" ? line.waiting : null,
              }
            : line,
        ),
      };
    case "output":
      return {
        ...progress,
        lines: progress.lines.map((line) =>
          line.step === event.step ? { ...line, outputs: [...line.outputs, event.text] } : line,
        ),
      };
    case "waiting":
      return {
        ...progress,
        lines: progress.lines.map((line) =>
          line.step === event.step ? { ...line, waiting: event.text } : line,
        ),
      };
    case "stillWorking":
      return { ...progress, knowing: event.sessionIds };
    case "finished":
      return { ...progress, finished: { ok: event.ok, message: event.message } };
  }
}

export type AgentCount = number | "counting" | "unseen";

export const unseenAgents = dayEnd.unseen;

export function freeMessage(
  target: "free" | "freeNow",
  agents: number | "unseen",
  minutes: number,
): string {
  if (agents === "unseen") return unseenAgents();
  if (agents === 0) return pausing.nobody();
  return target === "freeNow"
    ? pausing.stopsNow({ count: agents })
    : pausing.waitsFirst({ count: agents, minutes: String(minutes) });
}

export function parkedLine(mode: WindowsMode): string {
  return mode.parked === 0 ? dayEnd.isFree() : dayEnd.freeKept({ count: mode.parked });
}

export type ModeSource = {
  read: () => Promise<WindowsMode>;
  run: (
    target: Target,
    onEvent: (event: ModeEvent) => void,
    knowing?: string[],
  ) => Promise<boolean>;
  cancel: () => Promise<boolean>;
  startsFreeing?: () => Promise<boolean>;
};

function said(error: unknown): string {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : dayEnd.noText();
}

export function problemOf(error: unknown): string {
  return said(error);
}

export const coreMode: ModeSource = {
  read: async () => {
    const mode = parseMode(await invoke("windows_mode"));
    if (!mode) throw new Error(dayEnd.oddState());
    return mode;
  },
  run: async (target, onEvent, knowing) => {
    const channel = new Channel<unknown>((message) => {
      const event = parseEvent(message);
      if (event) onEvent(event);
    });
    const ok: unknown = await invoke("switch_windows_mode", {
      target,
      onEvent: channel,
      knowing: knowing ?? null,
    });
    return ok === true;
  },
  cancel: async () => (await invoke("cancel_windows_mode")) === true,
  startsFreeing: async () => (await invoke("demo_free")) === true,
};
