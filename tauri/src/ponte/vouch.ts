import type { Computer } from "../computer.ts";
import type { AccountEnded, AccountMachine, VouchAsked } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { joinEnd, vouch } from "../words/joining.ts";
import { either } from "../words/lists.ts";
import { isUnnamed, nameOf } from "./hub.ts";

export type Asked = VouchAsked & { endsAt: number };

export type Vouching = { asked: Asked } & (
  | { at: "asking" }
  | { at: "confirming"; typed: string }
  | { at: "over"; said: Said; mayRetry?: boolean }
);

export type Said = { title: string; lines: string[]; isGood: boolean };

const bad = (title: string, ...lines: string[]): Said => ({ title, lines, isGood: false });
const elsewhere = () => bad(vouch.elsewhere());
const tooLate = () => bad(vouch.tooLate(), vouch.startThere());
const gone = () => bad(vouch.gone(), vouch.nothingHere());
const notOpened = () => bad(vouch.notOpened(), joinEnd.nothing());
const unsure = () => bad(vouch.unsure(), vouch.lookThere());

export function saidOf(ended: AccountEnded, here: Computer, on: string): Said | null {
  if (ended === "vouched")
    return {
      title: vouch.approved(),
      lines: [vouch.mayOpen({ server: on })],
      isGood: true,
    };
  if (ended === "givenUp" || ended === "cancelled") return null;
  if (typeof ended !== "object" || !("notDone" in ended)) return unsure();
  switch (ended.notDone) {
    case "noAnswer":
      return unsure();
    case "wrongNumber":
      return bad(joinEnd.notEqual(), joinEnd.stopNow(), vouch.byMistake());
    case "expired":
      return tooLate();
    case "tooManyTries":
    case "tooManyToday":
      return bad(joinEnd.enough(), joinEnd.tomorrow());
    case "answeredElsewhere":
      return elsewhere();
    case "notThere":
      return gone();
    case "notAccepted":
      return bad(
        joinEnd.notConfirmed(),
        vouch.wasCanceled({ lock: here === "mac" ? "Touch ID" : "Windows Hello" }),
      );
    case "failed":
      return bad(vouch.failed(), vouch.startThere());
    default:
      return bad(vouch.failed(), vouch.lookThere());
  }
}

const SOON = 3000;

export const timed = (all: readonly VouchAsked[], before: readonly Asked[], now: number): Asked[] =>
  all.map((one) => ({
    ...one,
    endsAt:
      before.find(({ request }) => request === one.request)?.endsAt ?? now + one.secondsLeft * 1000,
  }));

const openIn = (all: readonly Asked[], replied: ReadonlySet<number>): Vouching | null => {
  const asked = all.find((one) => !one.answered && !replied.has(one.request));
  return asked ? { asked, at: "asking" } : null;
};

const isOpen = (request: number, all: readonly Asked[]): boolean =>
  all.some((one) => one.request === request && !one.answered);

export function afterAnswer(
  asked: Asked,
  ended: AccountEnded,
  all: readonly Asked[],
  here: Computer,
  on: string,
): Vouching | null {
  const hasFailed = typeof ended === "object" && "notDone" in ended && ended.notDone === "failed";
  if (hasFailed && isOpen(asked.request, all))
    return { asked, at: "over", said: notOpened(), mayRetry: true };
  const said = saidOf(ended, here, on);
  return said === null ? null : { asked, at: "over", said };
}

export function nextOf(
  now: Vouching | null,
  all: readonly Asked[],
  replied: ReadonlySet<number>,
  isTyping = false,
  at = 0,
): Vouching | null {
  if (now === null) return openIn(all, replied);
  if (now.at === "over" && now.mayRetry && !isOpen(now.asked.request, all))
    return { asked: now.asked, at: "over", said: now.said };
  if (now.at !== "asking") return now;
  const same = all.find(({ request }) => request === now.asked.request);
  if (same === undefined) {
    if (!isTyping) return openIn(all, replied);
    const isLate = at >= now.asked.endsAt - SOON;
    return { asked: now.asked, at: "over", said: isLate ? tooLate() : gone() };
  }
  return same.answered ? { asked: same, at: "over", said: elsewhere() } : now;
}

const systems = {
  mac: vouch.onMac,
  windows: vouch.onWindows,
  linux: vouch.onLinux,
  unknown: vouch.onOther,
} as const;

export function whereToVouch(
  by: readonly string[],
  names: Readonly<Record<string, string>>,
  machines: readonly Pick<AccountMachine, "machine" | "saysItIs">[],
): string {
  const places = by.map((machine) => {
    const name = names[machine];
    if (name !== undefined && !isUnnamed(name)) return vouch.onNamed({ name });
    const seen = machines.find((one) => one.machine === machine);
    return (seen ? systems[seen.saysItIs] : vouch.onOther)();
  });
  const all = [...new Set(places)];
  const where = all.length === 0 ? vouch.onOther() : either(all);
  return vouch.openThere({ place: where });
}

export const confirms = (
  one: Pick<HostListed, "machine" | "controls">,
  all: readonly HostListed[],
): string[] =>
  one.controls
    ? all
        .filter((it) => !it.controls && !it.waiting && it.machine !== one.machine)
        .map((it) => vouch.takesOut({ name: nameOf(it) }))
    : [];

export function leavesToo(
  vouched: readonly string[],
  names: Readonly<Record<string, string>>,
  on: string,
): string[] {
  const called = vouched.map((machine) => {
    const name = names[machine];
    return name === undefined
      ? vouch.otherLeavesToo({ server: on })
      : vouch.leavesToo({ name, server: on });
  });
  return [...new Set(called)];
}
