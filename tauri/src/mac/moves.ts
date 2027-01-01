import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useRefresh, type Refresh } from "../shell/refresh.ts";
import type { Link } from "./macView.ts";
import { togetherWords } from "./movedTogether.ts";
import { onMac } from "../words/computers.ts";
import { buttons } from "../words/shared.ts";

export type MoveKind = "toWindows" | "toMac" | "stop" | "message" | "park" | "parkNow" | "resume";

export type MoveResult =
  | { outcome: "done" }
  | { outcome: "asks"; text: string }
  | { outcome: "notOffered" }
  | { outcome: "refused" }
  | { outcome: "expired" }
  | { outcome: "failed"; why: string }
  | { outcome: "notTried" }
  | { outcome: "unread" };

export type MoveStep = { agent: number; agents: number; step: string; done: number; of: number };

export type MoveNote = { text: string; problem: boolean; asks?: boolean };

export const actionOf: Record<MoveKind, string> = {
  toWindows: "crossing.toWindows",
  toMac: "crossing.toMac",
  stop: "session.stop",
  message: "session.message",
  park: "mac.park",
  parkNow: "mac.park",
  resume: "mac.resume",
};

export const moveTexts = {
  get send() {
    return onMac.send();
  },
  get stop() {
    return onMac.stop();
  },
  get park() {
    return onMac.pause();
  },
  get parkNow() {
    return onMac.pauseNow();
  },
  get parkAsk() {
    return onMac.pauseAsk();
  },
  get resume() {
    return onMac.resume();
  },
  get failed() {
    return onMac.failed();
  },
  get unknown() {
    return onMac.unknown();
  },
  get refused() {
    return onMac.refused();
  },
  get expired() {
    return onMac.expired();
  },
  get notOffered() {
    return onMac.notOffered();
  },
  get unread() {
    return onMac.unread();
  },
  get cancel() {
    return buttons.cancel();
  },
};

const doneWords: Record<MoveKind, (count: number) => string> = {
  toWindows: (count) => onMac.came({ count }),
  toMac: onMac.went,
  stop: onMac.stopped,
  message: onMac.sent,
  park: onMac.paused,
  parkNow: onMac.pausedNow,
  resume: onMac.resumed,
};

export function waitWords(seconds: number): string {
  if (seconds < 60) return `${seconds} s`;
  const minutes = String(Math.floor(seconds / 60));
  const rest = seconds % 60;
  return rest === 0 ? `${minutes} min` : onMac.andSeconds({ minutes, seconds: String(rest) });
}

export function parkMessage(
  background: number,
  inTerminal: number,
  waitSeconds: number | null,
): string {
  const time =
    waitSeconds === null ? onMac.someTime() : onMac.upTo({ time: waitWords(waitSeconds) });
  return [
    onMac.background({ count: background }),
    ...(inTerminal > 0 ? [onMac.inTerminal({ count: inTerminal })] : []),
    onMac.midTask({ time }),
  ].join(" ");
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseResult(value: unknown): MoveResult | null {
  if (!isRecord(value)) return null;
  const outcome = value["outcome"];
  if (outcome === "done" || outcome === "notOffered" || outcome === "refused") return { outcome };
  if (outcome === "expired" || outcome === "notTried" || outcome === "unread") return { outcome };
  const text = value["text"];
  if (outcome === "asks") return typeof text === "string" ? { outcome, text } : null;
  const why = value["why"];
  return outcome === "failed" && typeof why === "string" ? { outcome, why } : null;
}

export function parseResults(value: unknown): MoveResult[] | null {
  if (!Array.isArray(value)) return null;
  const parsed = value.map(parseResult);
  return parsed.every((result) => result !== null)
    ? parsed.filter((result) => result !== null)
    : null;
}

export function parseStep(value: unknown): MoveStep | null {
  if (!isRecord(value)) return null;
  const { agent, agents, step, done, of } = value;
  if (typeof step !== "string") return null;
  if (![agent, agents, done, of].every((number) => typeof number === "number")) return null;
  return {
    agent: Number(agent),
    agents: Number(agents),
    step,
    done: Number(done),
    of: Number(of),
  };
}

function whyWords(result: MoveResult): string {
  switch (result.outcome) {
    case "done":
      return "";
    case "asks":
      return result.text;
    case "refused":
      return moveTexts.refused;
    case "expired":
      return moveTexts.expired;
    case "notOffered":
      return moveTexts.notOffered;
    case "failed":
      return result.why;
    case "notTried":
      return "";
    case "unread":
      return moveTexts.unread;
  }
}

export function resultNote(
  kind: MoveKind,
  asked: number,
  results: MoveResult[],
  names: string[] = [],
): MoveNote {
  if (results.some((result) => result.outcome === "unread"))
    return { text: moveTexts.unread, problem: true };
  const question = results.find((result) => result.outcome === "asks");
  if (question) return { text: whyWords(question), problem: true, asks: true };
  const done = results.filter((result) => result.outcome === "done").length;
  const stayed = results.filter((result) => result.outcome === "notTried").length;
  const missed = results.find(
    (result) => result.outcome !== "done" && result.outcome !== "notTried",
  );
  if (!missed && stayed === 0 && done === asked)
    return { text: doneWords[kind](done), problem: false };
  if (kind === "toWindows" && asked > 1 && names.length === asked && results.length === asked) {
    const agents = results.map((result, at) => ({ name: names[at] ?? "", result }));
    const { title, lines } = togetherWords(agents, "Windows", "Mac", whyWords);
    return { text: [title, ...lines].join(" "), problem: true };
  }
  const why = missed ? whyWords(missed) : moveTexts.failed;
  const still = stayed === 0 ? "" : ` ${onMac.notTried({ count: stayed })}`;
  if (asked > 1)
    return {
      text: `${onMac.someCame({ done: String(done), asked: String(asked) })} ${why}${still}`,
      problem: true,
    };
  return { text: why, problem: true };
}

export function stepLine(step: MoveStep): string {
  const where =
    step.agents > 1
      ? `${onMac.place({ at: String(step.agent), total: String(step.agents) })} · `
      : "";
  return `${where}${step.step} (${step.done}/${step.of})`;
}

export function noteOf(
  kind: MoveKind,
  asked: number,
  answer: unknown,
  names: string[] = [],
): MoveNote {
  const results = parseResults(answer);
  return results
    ? resultNote(kind, asked, results, names)
    : { text: moveTexts.unknown, problem: true };
}

export function canMove(link: Link | null, offered: readonly string[], kind: MoveKind): boolean {
  return link === "live" && offered.includes(actionOf[kind]);
}

export function problemOf(error: unknown): string {
  return typeof error === "string" && error !== "" ? error : moveTexts.failed;
}

export type MoveSource = {
  offered: () => Promise<unknown>;
  run: (kind: MoveKind, sessions: string[], onStep: (step: MoveStep) => void) => Promise<unknown>;
};

export const coreMoves: MoveSource = {
  offered: () => invoke("mac_moves_offered"),
  run: (kind, sessions, onStep) => {
    const onEvent = new Channel<unknown>((message) => {
      const step = parseStep(message);
      if (step) onStep(step);
    });
    return invoke("mac_move", { kind, sessions, onEvent });
  },
};

export type Moves = {
  can: (kind: MoveKind) => boolean;
  running: boolean;
  step: MoveStep | null;
  note: MoveNote | null;
  run: (kind: MoveKind, sessions: string[], names?: string[]) => void;
  forget: () => void;
};

function textList(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item) => typeof item === "string") : [];
}

export type MoveShow = {
  running: (running: boolean) => void;
  step: (step: MoveStep | null) => void;
  note: (note: MoveNote | null) => void;
};

export async function lookAgain(refresh: Pick<Refresh, "now" | "looking">): Promise<void> {
  const stale = refresh.looking();
  await refresh.now();
  if (stale) await refresh.now();
}

export function moveRunner(
  source: MoveSource,
  look: () => Promise<void>,
  show: MoveShow,
): (kind: MoveKind, sessions: string[], names?: string[]) => Promise<void> {
  let busy = false;
  return async (kind, sessions, names = []) => {
    if (busy) return;
    busy = true;
    show.running(true);
    show.step(null);
    show.note(null);
    const asked = Math.max(sessions.length, 1);
    const answered = await source.run(kind, sessions, show.step).then(
      (answer) => {
        show.note(noteOf(kind, asked, answer, names));
        return true;
      },
      (error: unknown) => {
        show.note({ text: problemOf(error), problem: true });
        return false;
      },
    );
    show.step(null);
    if (answered) await look().catch(() => undefined);
    busy = false;
    show.running(false);
  };
}

export function useMacMoves(link: Link | null, source: MoveSource = coreMoves): Moves {
  const [offered, setOffered] = useState<string[]>([]);
  const [running, setRunning] = useState(false);
  const [step, setStep] = useState<MoveStep | null>(null);
  const [note, setNote] = useState<MoveNote | null>(null);

  useEffect(() => {
    let alive = true;
    if (link !== "live") return;
    source.offered().then(
      (answer) => {
        if (alive) setOffered(textList(answer));
      },
      () => {
        if (alive) setOffered([]);
      },
    );
    return () => {
      alive = false;
    };
  }, [link, source]);

  const refresh = useRefresh();
  const runner = useMemo(
    () =>
      moveRunner(source, () => lookAgain(refresh), {
        running: setRunning,
        step: setStep,
        note: setNote,
      }),
    [source, refresh],
  );
  const run = useCallback(
    (kind: MoveKind, sessions: string[], names?: string[]) => void runner(kind, sessions, names),
    [runner],
  );

  const can = useCallback((kind: MoveKind) => canMove(link, offered, kind), [link, offered]);

  const forget = useCallback(() => setNote(null), []);

  return { can, running, step, note, run, forget };
}

export const noMoves: Moves = {
  can: () => false,
  running: false,
  step: null,
  note: null,
  run: () => undefined,
  forget: () => undefined,
};
