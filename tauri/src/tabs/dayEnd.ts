import { Channel, invoke } from "@tauri-apps/api/core";
import { useCallback, useState } from "react";
import { advance, parseEvent, startProgress, type Progress } from "../bridge/windowsMode.ts";
import { parseStep, stepLine } from "../mac/moves.ts";
import { dayEnd, menuBar, parking } from "../words/pausing.ts";

export type DayEndAsk = "park" | "parkNow" | "resume" | { stopAnyway: { knowing: string[] } };

export type DayEndAgain = { withWindows: boolean };

export type DayEndAsks = { mac: boolean; windows: string[] | null };

export type DayEndFacts = {
  mac: string[];
  macTerminal: string[];
  windows: string[];
  windowsFree: boolean;
  windowsParked: number;
  withMac: boolean;
  isMacAway?: boolean;
  alone?: { hasOthers: boolean } | null;
};

export type DayEndResult = {
  windows: boolean | null;
  message: string;
  asks: DayEndAsks | null;
  done: boolean;
};

export type DayEndProgress = { mac: string | null; windows: Progress };

export type DayEndSource = {
  run: (
    ask: DayEndAsk,
    withMac: boolean,
    onStep: (step: unknown) => void,
    again?: DayEndAgain,
  ) => Promise<unknown>;
};

export const coreDayEnd: DayEndSource = {
  run: (ask, withMac, onStep, again) =>
    invoke("end_the_day_on_both", {
      ask,
      reach: { withMac, again: again ?? null },
      onStep: new Channel<unknown>(onStep),
    }),
};

export const helloLine = dayEnd.hello;

export function startDayEnd(withMac: boolean): DayEndProgress {
  return { mac: withMac ? helloLine() : null, windows: startProgress };
}

export function advanceDayEnd(progress: DayEndProgress, value: unknown): DayEndProgress {
  if (typeof value !== "object" || value === null) return progress;
  const side: unknown = Reflect.get(value, "side");
  const event: unknown = Reflect.get(value, "event");
  if (side === "mac") {
    const step = parseStep(event);
    return step ? { ...progress, mac: stepLine(step) } : progress;
  }
  if (side === "windows") {
    const mode = parseEvent(event);
    if (!mode) return progress;
    const windows = advance(progress.windows, mode);
    return {
      mac: progress.mac === helloLine() ? dayEnd.macAccepted() : progress.mac,
      windows: { ...windows, finished: null },
    };
  }
  return progress;
}

const names = (all: readonly string[]) => all.join(", ");

export const dayEndLabel = parking.endOfDayPlain;

export function dayEndHeadline(facts: DayEndFacts): string {
  if (facts.windowsFree && facts.windowsParked > 0) {
    return parking.parkedWindows({ count: facts.windowsParked });
  }
  if (facts.isMacAway) {
    const here = facts.windows.length;
    const count = here === 0 ? parking.nobody() : parking.running({ count: here });
    return parking.runningOnWindows({ running: count });
  }
  const running = facts.mac.length + facts.windows.length;
  if (running === 0) return parking.nobody();
  return parking.running({ count: running });
}

export function dayEndDetail(facts: DayEndFacts): string {
  if (facts.isMacAway) return dayEnd.awayHow();
  if (facts.alone)
    return facts.alone.hasOthers ? `${parking.how()} ${parking.othersGoOn()}` : parking.how();
  const mac = facts.withMac ? `Mac: ${facts.mac.length}` : parking.macSilent();
  const windows = facts.windowsFree ? parking.windowsFree() : `Windows: ${facts.windows.length}`;
  const open = facts.macTerminal.length;
  const terminal =
    open === 0 || !facts.withMac
      ? ""
      : ` ${open === 1 ? parking.oneOpenStays() : parking.openStay({ count: open })}`;
  const how = facts.withMac ? parking.how() : dayEnd.silentHow();
  return `${mac} · ${windows}. ${how}${terminal}`;
}

export function offButton(facts: DayEndFacts): string {
  return facts.withMac || facts.alone ? parking.all() : dayEnd.onlyWindows();
}

export function offNowButton(facts: DayEndFacts): string {
  return facts.withMac || facts.alone ? parking.now() : dayEnd.freeNow();
}

export function confirmTitle(facts: DayEndFacts): string {
  return facts.withMac || facts.alone ? parking.askAll() : dayEnd.askOnlyWindows();
}

export function confirmMessage(facts: DayEndFacts): string {
  const parts: string[] = [];
  if (facts.withMac && facts.mac.length > 0)
    parts.push(parking.onMac({ agents: names(facts.mac) }));
  if (facts.windows.length > 0) {
    parts.push(parking.onWindows({ agents: names(facts.windows) }));
  }
  parts.push(parking.inBackground());
  if (facts.withMac && facts.macTerminal.length > 0) {
    parts.push(parking.terminals({ agents: names(facts.macTerminal) }));
  }
  parts.push(parking.picksUp());
  if (!facts.alone) {
    parts.push(
      facts.withMac ? dayEnd.macFirst() : facts.isMacAway ? parking.macAway() : parking.macQuiet(),
    );
  } else if (facts.alone.hasOthers) parts.push(parking.othersGoOn());
  return parts.join("\n\n");
}

export type DayEndQuestion = {
  facts: DayEndFacts;
  request: (ask: DayEndAsk) => [ask: DayEndAsk, withMac: boolean];
};

export function questionOf(asked: DayEndFacts | null, _now: DayEndFacts): DayEndQuestion | null {
  return asked && { facts: asked, request: (ask) => [ask, asked.withMac] };
}

export function canTurnOff(facts: DayEndFacts): boolean {
  return !facts.windowsFree && facts.mac.length + facts.windows.length > 0;
}

function parseAsks(value: unknown): DayEndAsks | null {
  if (typeof value !== "object" || value === null) return null;
  const mac: unknown = Reflect.get(value, "mac");
  const windows: unknown = Reflect.get(value, "windows");
  if (typeof mac !== "boolean") return null;
  const ids = Array.isArray(windows) ? windows.filter((id) => typeof id === "string") : null;
  return { mac, windows: ids };
}

export function answerOf(
  asks: DayEndAsks,
  answer: "wait" | "stop",
): [ask: DayEndAsk, withMac: boolean, again: DayEndAgain] {
  const ask: DayEndAsk =
    answer === "wait" ? "park" : { stopAnyway: { knowing: asks.windows ?? [] } };
  return [ask, asks.mac, { withWindows: asks.windows !== null }];
}

export function parseDayEnd(value: unknown): DayEndResult | null {
  if (typeof value !== "object" || value === null) return null;
  const message: unknown = Reflect.get(value, "message");
  const windows: unknown = Reflect.get(value, "windows");
  if (typeof message !== "string") return null;
  if (windows !== null && typeof windows !== "boolean") return null;
  const asks = parseAsks(Reflect.get(value, "asks"));
  const mac: unknown = Reflect.get(value, "mac");
  const macDone = typeof mac === "object" && mac !== null && Reflect.get(mac, "is") === "done";
  const done = asks === null && (windows ?? macDone);
  return { windows, message, asks, done };
}

const unknownAnswer = dayEnd.unknown;

export type DayEnd = {
  running: DayEndAsk | null;
  progress: DayEndProgress | null;
  message: string | null;
  ok: boolean;
  asks: DayEndAsks | null;
  run: (ask: DayEndAsk, withMac: boolean, again?: DayEndAgain) => void;
  forget: () => void;
};

export function useDayEnd(source: DayEndSource = coreDayEnd, after: () => void = () => {}): DayEnd {
  const [running, setRunning] = useState<DayEndAsk | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [ok, setOk] = useState(false);
  const [asks, setAsks] = useState<DayEndAsks | null>(null);
  const [progress, setProgress] = useState<DayEndProgress | null>(null);
  const run = useCallback(
    (ask: DayEndAsk, withMac: boolean, again?: DayEndAgain) => {
      setRunning(ask);
      setMessage(null);
      setAsks(null);
      setProgress(startDayEnd(withMac));
      source
        .run(
          ask,
          withMac,
          (step) => setProgress((before) => advanceDayEnd(before ?? startDayEnd(withMac), step)),
          again,
        )
        .then(
          (answer) => {
            const result = parseDayEnd(answer);
            setOk(result?.done === true);
            setAsks(result?.asks ?? null);
            setMessage(result?.message ?? unknownAnswer);
          },
          (error: unknown) => {
            setOk(false);
            setMessage(error instanceof Error ? error.message : String(error));
          },
        )
        .finally(() => {
          setRunning(null);
          after();
        });
    },
    [source, after],
  );
  const forget = useCallback(() => {
    setAsks(null);
    setMessage(null);
    setProgress(null);
  }, []);
  return { running, progress, message, ok, asks, run, forget };
}

export function runningLine(ask: DayEndAsk, withMac = true, isAlone = false): string {
  if (isAlone && ask !== "resume") return `${menuBar.freeing()}…`;
  if (!withMac) return ask === "resume" ? dayEnd.resumesWindows() : dayEnd.freesWindows();
  return ask === "resume" ? dayEnd.resumesBoth() : dayEnd.pausesBoth();
}
