import type { Computer } from "../computer.ts";
import type { AccountEnded, AccountNews, Met } from "../host/people.ts";
import { join, joinEnd, joinStep } from "../words/joining.ts";

export type Joining =
  | { at: "calling" }
  | { at: "waiting" }
  | { at: "numbers"; met: Met; endsAt: number }
  | { at: "confirming"; met: Met; endsAt: number; typed: string }
  | { at: "theirs"; met: Met; endsAt: number }
  | { at: "vouch"; met: Met; endsAt: number; by: string[] }
  | { at: "joined"; machine: string }
  | { at: "unsure" }
  | { at: "failed"; ended: AccountEnded; step: number };

export const steps = (): string[] => [
  joinStep.found(),
  joinStep.keys(),
  joinStep.numbers(),
  joinStep.linked(),
];

export type After = "again" | "account" | "close";
export type Failure = { title: string; lines: string[]; first: After; second: After | null };

export const calling: Joining = { at: "calling" };
export const waiting: Joining = { at: "waiting" };

const again = (title: string, line: string): Failure => ({
  title,
  lines: [line],
  first: "again",
  second: null,
});
const account = (title: string, line: string): Failure => ({
  title,
  lines: [line],
  first: "account",
  second: null,
});
const closing = (title: string, lines: string[], second: After | null = null): Failure => ({
  title,
  lines,
  first: "close",
  second,
});

export function failureOf(ended: AccountEnded, here: Computer): Failure {
  const why = typeof ended === "object" && "notDone" in ended ? ended.notDone : null;
  const lock = here === "mac" ? "Touch ID" : "Windows Hello";
  switch (why) {
    case "wrongNumber":
      return closing(joinEnd.notEqual(), [joinEnd.stopNow(), joinEnd.byMistake()], "again");
    case "wrongNumberThere":
      return closing(joinEnd.wrongThere(), [joinEnd.typedRight(), joinEnd.byMistake()], "again");
    case "notVouched":
      return closing(joinEnd.saidNo(), [joinEnd.nothing()], "again");
    case "otherStopped":
      return again(joinEnd.otherStopped(), joinEnd.inBoth());
    case "expired":
      return again(joinEnd.expired(), joinEnd.numbersExpired());
    case "notAccepted":
      return again(joinEnd.notConfirmed(), joinEnd.wasCanceled({ lock }));
    case "needsUpdate":
      return closing(joinEnd.oldHere(), [joinEnd.updateHere()]);
    case "twoOthers":
      return account(joinEnd.twoOthers(), joinEnd.oneAtATime());
    case "tooManyTries":
    case "tooManyToday":
      return closing(joinEnd.enough(), [joinEnd.tomorrow()]);
    case "noServer":
    case "noAnswer":
      return again(joinEnd.noServer(), joinEnd.stillLinked());
    case "moving":
      return again(joinEnd.moving(), joinEnd.waitMove());
    case "noKey":
      return again(joinEnd.noAnswer({ lock }), joinEnd.checkLock());
    case "forgottenHere":
      return closing(joinEnd.forgotten(), [joinEnd.forgottenBy()]);
    case "needsAVouch":
      return closing(join.needsYes(), [joinEnd.differentLinks()]);
    case "anotherAccount":
      return account(joinEnd.otherAccount(), joinEnd.enterOther());
    case "notInAnAccount":
      return account(joinEnd.enterFirst(), joinEnd.bothNeed());
    default:
      return again(joinEnd.failed(), joinEnd.failedLine());
  }
}

export const wasForgotten = (joining: Joining): boolean =>
  joining.at === "failed" &&
  typeof joining.ended === "object" &&
  "notDone" in joining.ended &&
  joining.ended.notDone === "forgottenHere";

const reached: Record<Joining["at"], number> = {
  calling: 0,
  waiting: 0,
  numbers: 2,
  confirming: 3,
  theirs: 3,
  vouch: 3,
  joined: 4,
  unsure: 3,
  failed: 0,
};

export const stepOf = (joining: Joining): number =>
  joining.at === "failed" ? joining.step : reached[joining.at];

const isEarly = (joining: Joining): joining is Extract<Joining, { at: "calling" | "waiting" }> =>
  joining.at === "calling" || joining.at === "waiting";

const isUnsure = (ended: AccountEnded) =>
  ended === "unknown" ||
  ended === "unsure" ||
  (typeof ended === "object" && "notDone" in ended && ended.notDone === "incomplete");

export function hear(joining: Joining, news: AccountNews, now: number): Joining {
  if (joining.at === "joined" || joining.at === "unsure" || joining.at === "failed") return joining;
  if (news === "waitsForOther") return joining.at === "waiting" ? joining : waiting;
  if (news === "waitsForTheirYes") {
    return isEarly(joining) ? joining : { at: "theirs", met: joining.met, endsAt: joining.endsAt };
  }
  if (typeof news === "object" && "waitsForAVouch" in news) {
    const { secondsLeft, by } = news.waitsForAVouch;
    return isEarly(joining)
      ? joining
      : { at: "vouch", met: joining.met, endsAt: now + secondsLeft * 1000, by };
  }
  if ("met" in news) {
    return isEarly(joining)
      ? { at: "numbers", met: news.met, endsAt: now + news.met.secondsLeft * 1000 }
      : joining;
  }
  const { ended } = news;
  if (typeof ended === "object" && "joined" in ended) {
    return { at: "joined", machine: ended.joined.machine };
  }
  if (isUnsure(ended)) return { at: "unsure" };
  const isWrong =
    typeof ended === "object" &&
    "notDone" in ended &&
    (ended.notDone === "wrongNumber" || ended.notDone === "wrongNumberThere");
  return {
    at: "failed",
    ended,
    step: isWrong ? Math.min(reached.numbers, stepOf(joining)) : stepOf(joining),
  };
}

export const onlyDigits = (typed: string): string => typed.replaceAll(/[^0-9]/g, "").slice(0, 6);

export function send(joining: Joining, typed: string): Joining {
  return joining.at === "numbers" && /^[0-9]{6}$/.test(typed) && !isOwn(typed, joining.met)
    ? { ...joining, at: "confirming", typed }
    : joining;
}

export const isOwn = (typed: string, met: Met): boolean => typed === met.number;

export const spaced = (number: string): string => `${number.slice(0, 3)} ${number.slice(3)}`;

export function leftOf(endsAt: number, now: number): string {
  const seconds = Math.max(0, Math.ceil((endsAt - now) / 1000));
  return join.endsIn({
    left: `${Math.floor(seconds / 60)}:${`${seconds % 60}`.padStart(2, "0")}`,
  });
}
