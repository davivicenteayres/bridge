import pairs from "../../../Resources/words/host.json";
import { shownValues, upValues, type Shown, type Up } from "../agents.ts";
import { clock, day, spokenOf } from "../words/language.ts";
import { sessionErrors } from "../words/opening.ts";
import { people } from "../words/shared.ts";

const bundled = spokenOf(pairs);
type Phrases = typeof bundled;
export type Why = keyof Phrases["why"];
export type Arrival = "awake" | "asleep" | "copyAwake";
export type Because =
  | { refused: Why }
  | "notConfirmed"
  | "boxFailed"
  | "lineLost"
  | "cancelled"
  | "twoAwake"
  | "forgotten"
  | "joinAgain"
  | "noAnswer";
export type Moved =
  | { arrived: Arrival }
  | { arrivedStillListed: Arrival }
  | { stayed: Because }
  | { unsettled: Because };
export type HereNow =
  | { arrived: Arrival }
  | "back"
  | "backAsleep"
  | "copyAwake"
  | "neverArrives"
  | "thePersonTurnedItOn"
  | "gaveWay";

export type AgentKind = "claude" | "unknown";
export type HostAgent = {
  kind: AgentKind;
  id: string;
  name: string;
  project: string;
  shown: Shown;
  inTerminal: boolean;
  canStop: boolean;
  messagesWaiting: number;
  isMoving: boolean;
};
export type HostPreset = {
  kind: AgentKind;
  id: string;
  name: string;
  skipsPermissions: boolean;
};
export type HostList = { agents: HostAgent[]; presets: HostPreset[]; projects: string[] };
export type LeftOut = {
  why: { through: string } | "notOpenFromOutside" | "claudeCodeWontRead" | null;
  skipsPermissions: boolean;
  readsOutside: boolean;
};
export type KnownCrossing = { id: string; machine: string; name: string | null };
export type Stuck = {
  crossing: string;
  machine: string;
  agent: string;
  name: string | null;
  may: "turnOn" | "turnOnAnyway" | "cancel" | "takeBack" | "choose";
  two: { here: Stands; there: Stands } | null;
};
export type Stands = { changed: number | null; messages: number | null };
export type KeptAside = {
  crossing: string;
  name: string | null;
  folder: string;
  commit: string | null;
};
export type HostSystem = "mac" | "windows" | "linux" | "unknown";
export const stops = [
  "twoOfIt",
  "oneWentBack",
  "unreadable",
  "olderThere",
  "noDiskThere",
  "noDiskHere",
] as const;
export type Stopped = (typeof stops)[number];
export type HostListed = {
  machine: string;
  name: string | null;
  system: HostSystem | null;
  controls: boolean;
  waiting: boolean;
  vouched?: string[];
  stopped?: Stopped | null;
};

export type ClaudeLine = { sign: "comes" | "goes" | "stays" | "skips"; text: string };
export type ClaudeChange = {
  path: string;
  kind: "added" | "removed" | "edited";
  lines: ClaudeLine[];
  come: number;
  go: number;
  isCut: boolean;
};
export type OrdersAsked = { changes: ClaudeChange[]; secondsLeft: number };
export type HostCode = {
  folder: string;
  branch: string;
  seen: string;
  new: string[];
  moreNew: number;
  others: number;
  someoneElse: boolean;
  through: string[];
};

export type Ended =
  | { moved: Moved }
  | { here: HereNow }
  | {
      crossings: KnownCrossing[];
      stuck: Stuck[];
      unreadable: number;
      kept: KeptAside[];
    }
  | { setAside: number }
  | { refused: Why }
  | { agents: HostList }
  | { code: HostCode }
  | { stopped: { stillListed: boolean } }
  | { opened: { name: string; withoutReading: boolean; seen: Up } }
  | { said: "delivered" | "queued" | "queuedBehindPermission" }
  | "noRoad"
  | "notSent"
  | "notConfirmed"
  | "boxFailed"
  | "cancelled"
  | "unsure"
  | "forgotten"
  | "joinAgain";

export type News =
  | { goes: { at: number; of: number } }
  | { opensWithout: LeftOut }
  | { isBig: Big }
  | { ordersClaude: OrdersAsked }
  | { ended: Ended };

export type Landing = {
  kind: AgentKind;
  name: string;
  preset: string;
  project: string | null;
  creates?: true;
};
export type Request =
  | { kind: "agents"; on: string }
  | { kind: "stop"; on: string; agent: string }
  | { kind: "open"; on: string; opening: Landing & { message: string } }
  | { kind: "say"; on: string; agent: string; text: string }
  | { kind: "sendAway"; on: string; agent: string; landing: Landing; code?: string }
  | { kind: "bringHere"; on: string; agent: string; landing: Landing; code?: string }
  | { kind: "code"; on: string | null; agent: string }
  | { kind: "turnOnHere"; crossing: string; may: "turnOn" | "turnOnAnyway" | "takeBack" }
  | { kind: "choose"; crossing: string; stays: "here" | "there" }
  | { kind: "cancelComing"; crossing: string }
  | { kind: "setUnreadableAside" }
  | { kind: "sawKeptAside"; crossing: string; isTalk: boolean }
  | { kind: "crossings" };

export type Unasked = "notOpen" | "nothingKept" | "tooLong" | "alreadyAsked";
export type Big = { bytes: number; slowUntil: number | null };

export type Step =
  | "asking"
  | "confirming"
  | { at: number; of: number }
  | { big: Big }
  | { claude: OrdersAsked; since: number };
export type HostShown = { agent: string; there: string };

export function machineOf(request: Request): string | null {
  return "on" in request ? request.on : null;
}

export const isMove = (request: Request) =>
  request.kind === "sendAway" || request.kind === "bringHere";
export const changesCrossings = (request: Request) =>
  isMove(request) ||
  ["turnOnHere", "choose", "cancelComing", "setUnreadableAside"].includes(request.kind);
export const isLook = (request: Request) =>
  ["agents", "crossings", "sawKeptAside", "code"].includes(request.kind);

function landingOf<T extends Landing>({ project, ...rest }: T) {
  return project === null ? rest : { ...rest, project };
}

const codeOf = (code: string | undefined) => (code === undefined ? {} : { code });

export function wireOf(request: Request): unknown {
  switch (request.kind) {
    case "crossings":
    case "setUnreadableAside":
      return request.kind;
    case "turnOnHere":
      return { turnOnHere: { crossing: request.crossing, may: request.may } };
    case "sawKeptAside":
      return {
        sawKeptAside: { crossing: request.crossing, ...(request.isTalk ? { isTalk: true } : {}) },
      };
    case "choose":
      return { choose: { crossing: request.crossing, stays: request.stays } };
    case "cancelComing":
      return { cancelComing: { crossing: request.crossing } };
    case "agents":
      return { agents: { on: request.on } };
    case "stop":
      return { stop: { on: request.on, agent: { agent: request.agent } } };
    case "open":
      return { open: { on: request.on, opening: landingOf(request.opening) } };
    case "say":
      return { say: { on: request.on, saying: { agent: request.agent, text: request.text } } };
    case "sendAway":
      return {
        sendAway: {
          to: request.on,
          agent: request.agent,
          landing: landingOf(request.landing),
          ...codeOf(request.code),
        },
      };
    case "bringHere":
      return {
        bringHere: {
          from: request.on,
          agent: request.agent,
          landing: landingOf(request.landing),
          ...codeOf(request.code),
        },
      };
    case "code":
      return { code: { on: request.on, agent: request.agent } };
  }
}

class NotRead extends Error {}

export function refuse(): never {
  throw new NotRead("not a word of the host");
}

export type Fields = Record<string, unknown>;

export function fields(value: unknown): Fields {
  if (typeof value !== "object" || value === null || Array.isArray(value)) refuse();
  return value as Fields;
}

export function one(value: unknown): [string, unknown] {
  if (typeof value === "string") return [value, undefined];
  const entries = Object.entries(fields(value));
  const only = entries[0];
  return entries.length === 1 && only ? only : refuse();
}

export const text = (value: unknown) => (typeof value === "string" ? value : refuse());
export const flag = (value: unknown) => (typeof value === "boolean" ? value : refuse());
export const count = (value: unknown) =>
  typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : refuse();
export const list = (value: unknown) => (Array.isArray(value) ? (value as unknown[]) : refuse());

export function among<const T extends string>(all: readonly T[], value: unknown): T {
  return all.find((known) => known === value) ?? refuse();
}

const whys = Object.keys(bundled.why) as Why[];
const why = (value: unknown) => among(whys, value);
const arrival = (value: unknown) => among(["awake", "asleep", "copyAwake"], value);

function because(value: unknown): Because {
  const [name, inside] = one(value);
  if (name === "refused") return { refused: why(inside) };
  return among(
    [
      "notConfirmed",
      "boxFailed",
      "lineLost",
      "cancelled",
      "twoAwake",
      "forgotten",
      "joinAgain",
      "noAnswer",
    ],
    value,
  );
}

export function readMoved(value: unknown): Moved {
  const [name, inside] = one(value);
  switch (name) {
    case "arrived":
      return { arrived: arrival(inside) };
    case "arrivedStillListed":
      return { arrivedStillListed: arrival(inside) };
    case "stayed":
      return { stayed: because(inside) };
    case "unsettled":
      return { unsettled: because(inside) };
    default:
      return refuse();
  }
}

function hereNow(value: unknown): HereNow {
  const [name, inside] = one(value);
  if (name === "arrived") return { arrived: arrival(inside) };
  return among(
    ["back", "backAsleep", "copyAwake", "neverArrives", "thePersonTurnedItOn", "gaveWay"],
    value,
  );
}

const agentKind = (value: unknown) => among(["claude", "unknown"], value);

function agent(value: unknown): HostAgent {
  const read = fields(value);
  return {
    kind: agentKind(read["kind"]),
    id: text(read["id"]),
    name: text(read["name"]),
    project: text(read["project"]),
    shown: among(shownValues, read["shown"]),
    inTerminal: flag(read["inTerminal"]),
    canStop: flag(read["canStop"]),
    messagesWaiting: count(read["messagesWaiting"]),
    isMoving: flag(read["isMoving"]),
  };
}

function preset(value: unknown): HostPreset {
  const read = fields(value);
  return {
    kind: agentKind(read["kind"]),
    id: text(read["id"]),
    name: text(read["name"]),
    skipsPermissions: flag(read["skipsPermissions"]),
  };
}

function outcome(value: unknown): Ended {
  const [name, inside] = one(value);
  switch (name) {
    case "agents": {
      const read = fields(inside);
      return {
        agents: {
          agents: list(read["agents"]).map(agent),
          presets: list(read["presets"]).map(preset),
          projects: list(read["projects"]).map(text),
        },
      };
    }
    case "stopped": {
      const read = fields(inside);
      return {
        stopped: { stillListed: flag(read["stillListed"]) },
      };
    }
    case "opened": {
      const read = fields(inside);
      const seen = read["seen"] === undefined ? "running" : among(upValues, read["seen"]);
      return {
        opened: { name: text(read["name"]), withoutReading: flag(read["withoutReading"]), seen },
      };
    }
    case "said":
      return { said: among(["delivered", "queued", "queuedBehindPermission"], inside) };
    case "notDone":
      return { refused: why(inside) };
    default:
      return refuse();
  }
}

function crossing(value: unknown): KnownCrossing {
  const read = fields(value);
  const landing = read["landing"];
  return {
    id: text(read["id"]),
    machine: text(read["with"]),
    name: landing === undefined || landing === null ? null : text(fields(landing)["name"]),
  };
}

function stuck(value: unknown): Stuck {
  const read = fields(value);
  return {
    crossing: text(read["crossing"]),
    machine: text(read["with"]),
    agent: text(read["agent"]),
    name: orNull(text, read["name"]),
    may: among(["turnOn", "turnOnAnyway", "cancel", "takeBack", "choose"], read["may"]),
    two: orNull(bothStand, read["two"]),
  };
}

function bothStand(value: unknown): { here: Stands; there: Stands } {
  const read = fields(value);
  return { here: stands(read["here"]), there: stands(read["there"]) };
}

function stands(value: unknown): Stands {
  const read = fields(value);
  return { changed: orNull(count, read["changed"]), messages: orNull(count, read["messages"]) };
}

export function unstick(it: Stuck, stays: "here" | "there" = "here"): Request {
  if (it.may === "cancel") return { kind: "cancelComing", crossing: it.crossing };
  return it.may === "choose"
    ? { kind: "choose", crossing: it.crossing, stays }
    : { kind: "turnOnHere", crossing: it.crossing, may: it.may };
}

function keptAside(value: unknown): KeptAside {
  const read = fields(value);
  return {
    crossing: text(read["crossing"]),
    name: orNull(text, read["name"]),
    folder: text(read["folder"]),
    commit: orNull(text, read["commit"]),
  };
}

function codeThere(value: unknown): HostCode {
  const read = fields(value);
  return {
    folder: text(read["folder"]),
    branch: text(fields(read["offer"])["branch"]),
    seen: text(read["seen"]),
    new: list(read["new"]).map(text),
    moreNew: count(read["moreNew"]),
    others: count(read["others"]),
    someoneElse: flag(read["someoneElse"]),
    through: list(read["through"]).map(text),
  };
}

function claudeLine(value: unknown): ClaudeLine {
  const read = fields(value);
  return {
    sign: among(["comes", "goes", "stays", "skips"], read["sign"]),
    text: text(read["text"]),
  };
}

function claudeChange(value: unknown): ClaudeChange {
  const read = fields(value);
  return {
    path: text(read["path"]),
    kind: among(["added", "removed", "edited"], read["kind"]),
    lines: list(read["lines"]).map(claudeLine),
    come: count(read["come"]),
    go: count(read["go"]),
    isCut: flag(read["isCut"]),
  };
}

function ended(value: unknown): Ended {
  const [name, inside] = one(value);
  switch (name) {
    case "moved":
      return { moved: readMoved(inside) };
    case "here":
      return { here: hereNow(inside) };
    case "crossings": {
      const read = fields(inside);
      return {
        crossings: list(read["known"]).map(crossing),
        stuck: list(read["stuck"]).map(stuck),
        unreadable: count(read["unreadable"]),
        kept: list(read["kept"]).map(keptAside),
      };
    }
    case "setAside":
      return { setAside: count(inside) };
    case "refused":
      return { refused: why(inside) };
    case "done":
      return outcome(inside);
    case "code":
      return { code: codeThere(inside) };
    default:
      return among(
        [
          "noRoad",
          "notSent",
          "notConfirmed",
          "boxFailed",
          "cancelled",
          "unsure",
          "forgotten",
          "joinAgain",
        ],
        value,
      );
  }
}

function leftOut(value: unknown): LeftOut {
  const read = fields(value);
  const rest = {
    skipsPermissions: flag(read["skipsPermissions"]),
    readsOutside: flag(read["readsOutside"]),
  };
  if (read["why"] === null || read["why"] === undefined) return { why: null, ...rest };
  const [name, inside] = one(read["why"]);
  if (name === "through") return { why: { through: text(inside) }, ...rest };
  return { why: among(["notOpenFromOutside", "claudeCodeWontRead"], read["why"]), ...rest };
}

const orNull = <T>(read: (value: unknown) => T, value: unknown) =>
  value === null || value === undefined ? null : read(value);

export function readComputers(value: unknown): HostListed[] {
  return list(value).map((computer) => {
    const read = fields(computer);
    return {
      machine: text(read["machine"]),
      name: orNull(text, read["name"]),
      system: orNull(
        (system) => among(["mac", "windows", "linux", "unknown"], system),
        read["system"],
      ),
      controls: flag(read["controls"]),
      waiting: flag(read["waiting"]),
      vouched: list(read["vouched"]).map(text),
      stopped: orNull((stopped) => among(stops, stopped), read["stopped"]),
    };
  });
}

function big(value: unknown): Big {
  const read = fields(value);
  const until = read["slowUntil"];
  return { bytes: count(read["bytes"]), slowUntil: until === null ? null : count(until) };
}

export function readNews(value: unknown): News {
  const [name, inside] = one(value);
  switch (name) {
    case "goes": {
      const read = fields(inside);
      return { goes: { at: count(read["at"]), of: count(fields(read["total"])["bytes"]) } };
    }
    case "isBig":
      return { isBig: big(inside) };
    case "ordersClaude":
      return {
        ordersClaude: {
          changes: list(fields(inside)["changes"]).map(claudeChange),
          secondsLeft: count(fields(inside)["secondsLeft"]),
        },
      };
    case "opensWithout":
      return { opensWithout: leftOut(inside) };
    case "ended":
      return { ended: ended(inside) };
    default:
      return refuse();
  }
}

const longestName = 60;
export const nameless = people.nameless;

export function clean(name: string): string {
  const kept = [...name]
    .map((letter) => (/[\p{Zs}\p{Zl}\p{Zp}\t\n\v\f\r\u0085]/u.test(letter) ? " " : letter))
    .filter((letter) => !/[\p{C}\p{Default_Ignorable_Code_Point}“”„‟"«»＂]/u.test(letter))
    .join("")
    .replace(/ +/g, " ")
    .replace(/^ /, "");
  const letters = [...kept];
  const words = letters.slice(0, longestName).join("").trim();
  if (words === "") return nameless();
  return letters.length > longestName ? `${words}…` : words;
}

export const shownAs = (agentName: string, there: string): HostShown => ({
  agent: clean(agentName),
  there: clean(there),
});

function fill(phrase: string, shown: HostShown, more: Record<string, string> = {}): string {
  const words: Record<string, string> = { ...shown, ...more };
  return phrase.replace(/\{(\w+)\}/g, (_, name: string) => words[name] ?? "");
}

const { steps, ends, leftOut: left, because: reasons, bits } = bundled;
const notSeen = {
  notYet: ends.openedNotYet,
  failed: ends.openedFailed,
  unseen: ends.openedUnseen,
};

const nobody = shownAs("", "");
const counted = (phrase: { one: string; other: string }, howMany: number) =>
  fill(howMany === 1 ? phrase.one : phrase.other, nobody, { count: String(howMany) });

export function stepLine(step: Step, request: Request, shown: HostShown): string {
  const asksFirst =
    request.kind === "choose" || (request.kind === "turnOnHere" && request.may !== "turnOn");
  if (step === "asking" && asksFirst) return fill(steps.askingFirst, shown);
  if (typeof step === "string") return fill(steps[step], shown);
  if ("claude" in step) return fill(steps.claude, shown);
  if ("big" in step) {
    const { bytes, slowUntil } = step.big;
    const size = Math.ceil(bytes / 1048576);
    const minutes = Math.max(1, Math.ceil((slowUntil === null ? size : size * 4) / 60));
    const time = counted(bits.minutes, minutes);
    const asks = fill(steps.big, shown, { size: String(size), time });
    if (slowUntil === null) return asks;
    return `${asks} ${fill(steps.slow, shown, { day: day(new Date(slowUntil * 1000), "UTC") })}`;
  }
  const percent = step.of === 0 ? 0 : Math.trunc((Math.min(step.at, step.of) / step.of) * 100);
  return fill(request.kind === "bringHere" ? steps.coming : steps.going, shown, {
    percent: String(percent),
  });
}

export function leftLines(
  out: LeftOut,
  shown: HostShown,
  called: (machine: string) => string = another,
): string[] {
  const said = [
    ...(out.skipsPermissions ? [fill(left.skipsPermissions, shown)] : []),
    ...(out.readsOutside ? [fill(left.readsOutside, shown)] : []),
  ];
  if (said.length === 0 || out.why === null) return said;
  if (typeof out.why === "string") return [...said, fill(left[out.why], shown)];
  return [...said, fill(left.through, shown, { through: clean(called(out.why.through)) })];
}

export const another = people.another;

function becauseWords(value: Because, shown: HostShown): string {
  return typeof value === "string"
    ? fill(reasons[value], shown)
    : fill(bundled.why[value.refused], shown);
}

function movedLine(moved: Moved, request: Request, shown: HostShown): string {
  const [here, there] = [bits.here, fill(bits.on, shown)];
  const places =
    request.kind === "bringHere" ? { where: here, origin: there } : { where: there, origin: here };
  if ("arrived" in moved) {
    const which = { awake: ends.arrived, asleep: ends.arrivedAsleep, copyAwake: ends.arrivedCopy };
    return fill(which[moved.arrived], shown, places);
  }
  if ("arrivedStillListed" in moved) {
    const arrived = movedLine({ arrived: moved.arrivedStillListed }, request, shown);
    return `${arrived} ${fill(ends.stillListed, shown, places)}`;
  }
  const reason = "stayed" in moved ? moved.stayed : moved.unsettled;
  if (reason === "twoAwake") return twoAwakeLine(shown);
  const words = { ...places, why: becauseWords(reason, shown) };
  if ("unsettled" in moved) return fill(ends.unsettled, shown, words);
  const isAsleep = typeof reason === "object" && reason.refused === "stoppedNotBack";
  return fill(isAsleep ? ends.stayedAsleep : ends.stayed, shown, words);
}

function hereLine(here: HereNow, shown: HostShown): string {
  const now = typeof here === "object" ? here.arrived : here;
  switch (now) {
    case "back":
    case "awake":
    case "thePersonTurnedItOn":
      return fill(ends.onHere, shown);
    case "backAsleep":
    case "asleep":
      return fill(ends.onHereAsleep, shown);
    case "copyAwake":
      return fill(ends.onHereCopy, shown);
    case "neverArrives":
    case "gaveWay":
      return fill(ends.cancelledComing, shown);
  }
}

const withoutClaude = new Set<Why>(["noClaude", "noClaudeOnServer", "noClaudeHere"]);

export const isWithoutClaude = (end: Ended | null) =>
  typeof end === "object" && end !== null && "refused" in end && withoutClaude.has(end.refused);

export const isSilence = (end: Ended | null): boolean =>
  end === "unsure" ||
  end === "noRoad" ||
  end === "notSent" ||
  (typeof end === "object" && end !== null && "refused" in end && end.refused === "unsure");

export function endLine(end: Ended, request: Request, shown: HostShown): string {
  if (isLook(request) && isSilence(end)) return fill(ends.notAnswered, shown);
  if (typeof end === "string") {
    return fill(ends[end], shown);
  }
  if ("moved" in end) return movedLine(end.moved, request, shown);
  if ("here" in end) return hereLine(end.here, shown);
  if ("refused" in end) {
    if (end.refused === "unsure") return fill(ends.unsure, shown);
    const words = fill(bundled.why[end.refused], shown);
    if (withoutClaude.has(end.refused))
      return `${words.slice(0, 1).toUpperCase()}${words.slice(1)}.`;
    return fill(ends.refused, shown, { why: words });
  }
  if ("stopped" in end) {
    return fill(end.stopped.stillListed ? ends.stoppedListed : ends.stopped, shown);
  }
  if ("opened" in end) {
    const named = shownAs(end.opened.name, shown.there);
    const { seen, withoutReading } = end.opened;
    if (seen !== "running") return fill(notSeen[seen], named);
    return fill(withoutReading ? ends.openedNotRead : ends.opened, named);
  }
  if ("setAside" in end) return fill(ends.setAside, shown);
  if ("said" in end) return fill(ends[end.said], shown);
  return "";
}

export const codeWords = bundled.code;

export const newProjectLine = (project: string) =>
  fill(codeWords.newProject, nobody, { project: clean(project) });

export const makesLine = (project: string, there: string, isComing: boolean) =>
  fill(isComing ? codeWords.makesHere : codeWords.makes, shownAs("", there), {
    project: clean(project),
  });

export const apartThroughLine = (name: string) => fill(codeWords.apartThrough, shownAs("", name));

export const apartLine = (there: string) => fill(codeWords.apart, shownAs("", there));

export function codeLines(there: HostCode, isComing: boolean): string[] {
  const more = String(there.moreNew);
  const files = there.new.map(clean).join(", ");
  const branch = isComing ? codeWords.branchComes : codeWords.branch;
  return [
    fill(branch, nobody, { branch: clean(there.branch) }),
    ...(there.others > 0 ? [fill(codeWords.changed, nobody, { count: String(there.others) })] : []),
    ...(files === ""
      ? []
      : [
          fill(there.moreNew > 0 ? codeWords.newMore : codeWords.new, nobody, {
            files,
            count: more,
          }),
        ]),
    ...(there.someoneElse ? [isComing ? codeWords.someoneElseComes : codeWords.someoneElse] : []),
    isComing ? codeWords.ignoredComes : codeWords.ignored,
    codeWords.stays,
  ];
}

export function noCodeLine(end: Ended | null, isComing: boolean, shown: HostShown): string {
  const refused = typeof end === "object" && end !== null && "refused" in end ? end.refused : null;
  if (refused === null || refused === "unsure")
    return isComing ? codeWords.notSeenComes : codeWords.notSeen;
  const cannot = isComing ? codeWords.cannotComes : codeWords.cannot;
  return fill(cannot, nobody, { why: fill(bundled.why[refused], shown) });
}

export const ordersLine = (request: Request, shown: HostShown): string =>
  fill(request.kind === "bringHere" ? codeWords.ordersCome : codeWords.ordersGo, shown);

export const countsLine = ({ lines, come, go, isCut }: ClaudeChange): string =>
  lines.length === 0 && !isCut
    ? codeWords.onlyMode
    : fill(codeWords.counts, nobody, { come: String(come), go: String(go) });

export const visible = (value: string): string =>
  value.replace(/[\p{C}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}]/gu, (hidden) =>
    hidden === "\n" || hidden === "\t"
      ? hidden
      : `⟨U+${(hidden.codePointAt(0) ?? 0).toString(16).toUpperCase()}⟩`,
  );

export const notAskedLine = (unasked: Unasked, shown: HostShown) =>
  fill(unasked === "tooLong" ? ends.tooLong : ends.notOpen, shown);

const commands = ["bridge-host allow", "bridge-host find-claude", "bridge-host join"];

export const commandIn = (line: string): string | null =>
  commands
    .map((command) => ({ command, at: line.lastIndexOf(command) }))
    .filter(({ at }) => at >= 0)
    .toSorted((before, after) => after.at - before.at)[0]?.command ?? null;

export const updateWords = bundled.update;

export const openPresets = ({ presets }: HostList) =>
  presets.filter(({ kind }) => kind !== "unknown");

export const updateForPresetsLine = (there: string) =>
  fill(bundled.update.presets, shownAs("", there));

export const noPresetsLine = (system: HostSystem | null, there: string) =>
  fill(bundled.noPresets[system === "linux" ? "linux" : "other"], shownAs("", there));

export function whenLine(seconds: number, now = new Date()): string {
  const at = new Date(seconds * 1000);
  const before = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  const isOn = (that: Date) => that.toDateString() === at.toDateString();
  const when = isOn(now)
    ? bits.today
    : isOn(before)
      ? bits.yesterday
      : fill(bits.onDay, nobody, { day: day(at) });
  return fill(bits.at, nobody, { day: when, clock: clock(at) });
}

function moreLine(messages: number | null): string {
  if (messages === null) return "";
  return messages === 0 ? bits.noneNew : counted(bits.moreNew, messages);
}

function talkLines(two: Stuck["two"], shown: HostShown): string[] {
  const line = (which: string, { changed, messages }: Stands) =>
    changed === null
      ? []
      : [fill(which, shown, { when: whenLine(changed), more: moreLine(messages) })];
  if (two === null) return [];
  return [...line(bundled.stuck.talkHere, two.here), ...line(bundled.stuck.talkThere, two.there)];
}

export const stuckLine = ({ may, two }: Stuck, shown: HostShown) =>
  [fill(bundled.stuck[may], shown), ...talkLines(two, shown)].join(" ");

export const manyLine = (howMany: number) =>
  fill(bundled.stuck.many, shownAs("", ""), { count: String(howMany) });

export const unreadableLine = (howMany: number) =>
  fill(bundled.stuck.unreadable, shownAs("", ""), { count: String(howMany) });

export const keptAsideLine = ({ name, folder, commit }: KeptAside) =>
  commit === null
    ? fill(bundled.stuck.keptTalk, shownAs(name ?? people.someAgent(), ""), { folder })
    : fill(bundled.stuck.keptAside, shownAs(name ?? people.someAgent(), ""), { folder, commit });

export const twoAwakeLine = (shown: HostShown) => fill(ends.twoAwake, shown);

export function nameProblem(name: string, isOpening: boolean): string | null {
  if (isOpening)
    return /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/.test(name) ? null : sessionErrors.invalidName();
  if (name.startsWith("-")) return sessionErrors.nameDash();
  if ([...name].length > 80) return sessionErrors.nameLong();
  return /\p{Cc}/u.test(name) ? sessionErrors.nameControl() : null;
}
