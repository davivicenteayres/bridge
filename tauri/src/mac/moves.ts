import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { Link } from "./macView.ts";

export type MoveKind = "toWindows" | "toMac" | "stop" | "park" | "resume";

export type MoveResult =
  | { outcome: "done" }
  | { outcome: "notOffered" }
  | { outcome: "refused" }
  | { outcome: "expired" }
  | { outcome: "failed"; why: string }
  | { outcome: "notTried" }
  | { outcome: "unread" };

export type MoveStep = { agent: number; agents: number; step: string; done: number; of: number };

export type MoveNote = { text: string; problem: boolean };

export const actionOf: Record<MoveKind, string> = {
  toWindows: "crossing.toWindows",
  toMac: "crossing.toMac",
  stop: "session.stop",
  park: "mac.park",
  resume: "mac.resume",
};

export const moveTexts = {
  send: "Mandar pro Mac",
  stop: "Parar",
  park: "Desligar tudo",
  resume: "Religar o Mac",
  failed: "A ação no Mac não andou.",
  unknown: "O núcleo respondeu num formato que a tela não conhece.",
  refused: "Recusado no Windows Hello: nada mudou no Mac.",
  expired: "O pedido venceu antes da aprovação: nada mudou no Mac.",
  notOffered: "O Mac não oferece essa ação.",
  unread:
    "O Mac respondeu num formato que esta Bridge não conhece, então não deu pra saber quem veio pra cá. Confira na aba Agentes.",
};

const doneWords: Record<MoveKind, (count: number) => string> = {
  toWindows: (count) => (count === 1 ? "Veio pra cá." : `Os ${count} vieram pra cá.`),
  toMac: () => "Foi pro Mac.",
  stop: () => "Parou no Mac.",
  park: () => "O Mac desligou tudo.",
  resume: () => "O Mac religou.",
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseResult(value: unknown): MoveResult | null {
  if (!isRecord(value)) return null;
  const outcome = value["outcome"];
  if (outcome === "done" || outcome === "notOffered" || outcome === "refused") return { outcome };
  if (outcome === "expired" || outcome === "notTried" || outcome === "unread") return { outcome };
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

function stayedWords(count: number): string {
  return count === 1
    ? "1 não foi tentado e continua no Mac."
    : `${count} não foram tentados e continuam no Mac.`;
}

export function resultNote(kind: MoveKind, asked: number, results: MoveResult[]): MoveNote {
  if (results.some((result) => result.outcome === "unread"))
    return { text: moveTexts.unread, problem: true };
  const done = results.filter((result) => result.outcome === "done").length;
  const stayed = results.filter((result) => result.outcome === "notTried").length;
  const missed = results.find(
    (result) => result.outcome !== "done" && result.outcome !== "notTried",
  );
  if (!missed && stayed === 0 && done === asked)
    return { text: doneWords[kind](done), problem: false };
  const why = missed ? whyWords(missed) : moveTexts.failed;
  const still = stayed === 0 ? "" : ` ${stayedWords(stayed)}`;
  if (asked > 1)
    return { text: `${done} de ${asked} vieram pra cá. ${why}${still}`, problem: true };
  return { text: why, problem: true };
}

export function stepLine(step: MoveStep): string {
  const where = step.agents > 1 ? `${step.agent} de ${step.agents} · ` : "";
  return `${where}${step.step} (${step.done}/${step.of})`;
}

export function noteOf(kind: MoveKind, asked: number, answer: unknown): MoveNote {
  const results = parseResults(answer);
  return results ? resultNote(kind, asked, results) : { text: moveTexts.unknown, problem: true };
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
  run: (kind: MoveKind, sessions: string[]) => void;
};

function textList(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((item) => typeof item === "string") : [];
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

  const run = useCallback(
    (kind: MoveKind, sessions: string[]) => {
      if (running) return;
      setRunning(true);
      setStep(null);
      setNote(null);
      const asked = Math.max(sessions.length, 1);
      source
        .run(kind, sessions, setStep)
        .then(
          (answer) => setNote(noteOf(kind, asked, answer)),
          (error: unknown) => setNote({ text: problemOf(error), problem: true }),
        )
        .finally(() => {
          setRunning(false);
          setStep(null);
        });
    },
    [running, source],
  );

  const can = useCallback((kind: MoveKind) => canMove(link, offered, kind), [link, offered]);

  return { can, running, step, note, run };
}

export const noMoves: Moves = {
  can: () => false,
  running: false,
  step: null,
  note: null,
  run: () => undefined,
};
