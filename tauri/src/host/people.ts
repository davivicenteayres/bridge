import { isPhoto, type PhotoKind } from "../profile/photo.ts";
import { among, count, fields, flag, list, one, refuse, text } from "./words.ts";

export type Provider = "github" | "google";
export type System = "mac" | "windows" | "linux" | "unknown";

export type AccountRequest =
  | { kind: "login"; with: Provider }
  | { kind: "logout" }
  | { kind: "account" }
  | { kind: "wasNotMe"; number: number }
  | { kind: "deleteAccount"; with: Provider }
  | { kind: "cancelDeletion" }
  | { kind: "join" }
  | { kind: "forget"; machine: string }
  | { kind: "startAgain" }
  | { kind: "switchAccount" }
  | { kind: "nameComputer"; machine: string; name: string }
  | { kind: "vouch"; request: number; typed: string | null }
  | AboutYou;

export type AboutYou =
  | { kind: "renameMe"; name: string }
  | { kind: "choosePhoto"; pixels: string }
  | { kind: "useAccountPhoto" }
  | { kind: "removePhoto" };

export type You = {
  machine: string | null;
  name: string;
  provider: Provider | null;
  photo: string | null;
  hasAccountPhoto: boolean;
  usesAccountPhoto: boolean;
};

export type Standing = "fine" | "cut" | "anotherAccount" | { loosensAt: number };

export type Unopened = { number: number; kind: PhotoKind; bytes: Uint8Array<ArrayBuffer> };

export type AccountMachine = {
  number: number;
  since: number;
  saysItIs: System;
  machine: string | null;
  isYou: boolean;
  isLinkedToYou: boolean;
  isLoose: boolean;
  isForgotten: boolean;
  enteredByCode: boolean;
};

export type Account = {
  hasNoOwner: boolean;
  deletesNow: boolean;
  mayCancel: boolean;
  deletion: { at: number; askedBy: number } | null;
  notDelivered: number[];
  links: [number, number][] | null;
  machines: AccountMachine[];
};

export type Met = {
  number: string;
  secondsLeft: number;
  with: { number: number; since: number; saysItIs: System; enteredByCode: boolean };
};

export type VouchWait = { secondsLeft: number; by: string[] };

export type VouchAsked = {
  request: number;
  on: string;
  secondsLeft: number;
  joins: string | null;
  answered: boolean;
};

const systems = ["mac", "windows", "linux", "unknown"] as const;

const accountWhys = [
  "noServer",
  "noAnswer",
  "noPort",
  "expired",
  "saidNo",
  "notAllowed",
  "busy",
  "providerBusy",
  "providerNoAnswer",
  "providerClosed",
  "notInAnAccount",
  "inAnotherAccount",
  "anotherAccount",
  "tooManyMachines",
  "tooManyToday",
  "mayNotCancel",
  "notThere",
  "forgotten",
  "noPower",
  "sameGroup",
  "notNewer",
  "twoOthers",
  "onlyReceives",
  "wrongNumber",
  "wrongNumberThere",
  "otherStopped",
  "incomplete",
  "notAccepted",
  "moving",
  "forgottenHere",
  "needsAVouch",
  "notVouched",
  "answeredElsewhere",
  "tooManyTries",
  "noKey",
  "notOpenYet",
  "needsUpdate",
  "failed",
] as const;
export type AccountWhy = (typeof accountWhys)[number];

const plainEnds = [
  "leftAccount",
  "accountChanged",
  "accountDeleted",
  "givenUp",
  "unknown",
  "cancelled",
  "notConfirmed",
  "boxFailed",
  "unsure",
  "forgot",
  "notForgot",
  "startAgain",
  "youChanged",
  "computerNamed",
  "vouched",
] as const;

export type AccountEnded =
  | (typeof plainEnds)[number]
  | { entered: { name: string | null } }
  | { account: Account }
  | { accountDeletedLater: { at: number } }
  | { joined: { machine: string } }
  | { switchedAccount: { hasLeft: boolean } }
  | { notDone: AccountWhy };

export type AccountNews =
  | "waitsForOther"
  | "waitsForTheirYes"
  | { met: Met }
  | { waitsForAVouch: VouchWait }
  | { ended: AccountEnded };

export function wireOfAccount(request: AccountRequest): unknown {
  switch (request.kind) {
    case "login":
      return { login: { with: request.with } };
    case "deleteAccount":
      return { deleteAccount: { with: request.with } };
    case "forget":
      return { forget: { machine: request.machine } };
    case "nameComputer":
      return { nameComputer: { machine: request.machine, name: request.name } };
    case "vouch":
      return { vouch: { request: request.request, typed: request.typed } };
    case "wasNotMe":
      return { wasNotMe: { number: request.number } };
    case "renameMe":
      return { renameMe: { name: request.name } };
    case "choosePhoto":
      return { choosePhoto: { pixels: request.pixels } };
    default:
      return request.kind;
  }
}

const orNothing = <T>(value: unknown, read: (value: unknown) => T): T | null =>
  value === null || value === undefined ? null : read(value);

const identity = (value: unknown) => {
  const read = text(value);
  return /^[0-9a-f]{64}$/.test(read) ? read : refuse();
};

export type Gone = { machine: string; isFromHere: boolean };
export type Forgotten = { machine: string; notTold: string[] };

export const readMachines = (value: unknown): string[] => list(value).map(identity);

export const readVouchAsked = (value: unknown): VouchAsked[] =>
  list(value).map((asked) => {
    const read = fields(asked);
    return {
      request: count(read["request"]),
      on: identity(read["on"]),
      secondsLeft: count(read["secondsLeft"]),
      joins: orNothing(read["joins"], identity),
      answered: orNothing(read["answered"], flag) ?? false,
    };
  });

export type ForgotYou = { machine: string; controls: boolean; by: string | null };

export const readForgotYou = (value: unknown): ForgotYou[] =>
  list(value).map((by) => {
    const read = fields(by);
    return {
      machine: identity(read["machine"]),
      controls: flag(read["controls"]),
      by: orNothing(read["by"], identity),
    };
  });

export const readGone = (value: unknown): Gone[] =>
  list(value).map((gone) => {
    const read = fields(gone);
    return { machine: identity(read["machine"]), isFromHere: flag(read["isFromHere"]) };
  });

export type ToldNames = Readonly<Record<number, string>>;

export const readToldNames = (value: unknown): ToldNames =>
  Object.fromEntries(
    list(value).map((told) => {
      const { number, name } = fields(told);
      if (typeof name !== "string") throw new Error("a told name is a word");
      return [count(number), name];
    }),
  );

export const readForgotten = (value: unknown): Forgotten[] =>
  list(value).map((gone) => {
    const read = fields(gone);
    return { machine: identity(read["machine"]), notTold: readMachines(read["notTold"]) };
  });

const system = (value: unknown) => among(systems, value);

function machine(value: unknown): AccountMachine {
  const read = fields(value);
  return {
    number: count(read["number"]),
    since: count(read["since"]),
    saysItIs: system(read["saysItIs"]),
    machine: orNothing(read["machine"], identity),
    isYou: flag(read["isYou"]),
    isLinkedToYou: flag(read["isLinkedToYou"]),
    isLoose: flag(read["isLoose"]),
    isForgotten: flag(read["isForgotten"]),
    enteredByCode: flag(read["enteredByCode"]),
  };
}

function link(value: unknown): [number, number] {
  const [from, to, ...more] = list(value).map(count);
  if (from === undefined || to === undefined || more.length > 0)
    throw new Error("a link is between two");
  return [from, to];
}

function account(value: unknown): Account {
  const read = fields(value);
  return {
    hasNoOwner: flag(read["hasNoOwner"]),
    deletesNow: flag(read["deletesNow"]),
    mayCancel: flag(read["mayCancel"]),
    deletion: orNothing(read["deletion"], (asked) => {
      const { at, askedBy } = fields(asked);
      return { at: count(at), askedBy: count(askedBy) };
    }),
    notDelivered: list(read["notDelivered"]).map(count),
    links: orNothing(read["links"], (links) => list(links).map(link)),
    machines: list(read["machines"]).map(machine),
  };
}

function met(value: unknown): Met {
  const read = fields(value);
  const other = fields(read["with"]);
  const number = text(read["number"]);
  return {
    number: /^[0-9]{6}$/.test(number) ? number : refuse(),
    secondsLeft: count(read["secondsLeft"]),
    with: {
      number: count(other["number"]),
      since: count(other["since"]),
      saysItIs: system(other["saysItIs"]),
      enteredByCode: flag(other["enteredByCode"]),
    },
  };
}

function ended(value: unknown): AccountEnded {
  const [name, inside] = one(value);
  switch (name) {
    case "entered":
      return { entered: { name: orNothing(fields(inside)["name"], text) } };
    case "account":
      return { account: account(inside) };
    case "accountDeletedLater":
      return { accountDeletedLater: { at: count(fields(inside)["at"]) } };
    case "joined":
      return { joined: { machine: identity(fields(inside)["machine"]) } };
    case "switchedAccount":
      return { switchedAccount: { hasLeft: flag(fields(inside)["hasLeft"]) } };
    case "notDone":
      return { notDone: among(accountWhys, inside) };
    default:
      return among(plainEnds, value);
  }
}

export function readAccountNews(value: unknown): AccountNews {
  const [name, inside] = one(value);
  switch (name) {
    case "met":
      return { met: met(inside) };
    case "waitsForAVouch": {
      const read = fields(inside);
      return {
        waitsForAVouch: { secondsLeft: count(read["secondsLeft"]), by: readMachines(read["by"]) },
      };
    }
    case "ended":
      return { ended: ended(inside) };
    default:
      return among(["waitsForOther", "waitsForTheirYes"], value);
  }
}

const photo = (value: unknown) => {
  const read = text(value);
  return isPhoto(read) ? read : refuse();
};

export function readYou(value: unknown): You {
  const read = fields(value);
  return {
    machine: identity(read["machine"]),
    name: orNothing(read["name"], text) ?? "",
    provider: orNothing(read["provider"], (site) => among(["github", "google"], site)),
    photo: orNothing(read["photo"], photo),
    hasAccountPhoto: flag(read["hasAccountPhoto"]),
    usesAccountPhoto: flag(read["usesAccountPhoto"]),
  };
}

const bytesOf = (value: string): Uint8Array<ArrayBuffer> => {
  try {
    return Uint8Array.from(atob(value), (letter) => letter.charCodeAt(0));
  } catch {
    return new Uint8Array();
  }
};

export function readUnopened(value: unknown): Unopened {
  const read = fields(value);
  return {
    number: count(read["number"]),
    kind: among(["png", "jpeg"], read["kind"]),
    bytes: bytesOf(text(read["bytes"])),
  };
}

export type Path = {
  machine: string;
  how: "direct" | "internet" | "none";
  lastSeen: number | null;
};

export type Reach = { server: "ok" | "noAnswer" | "refused"; wrongClocks: string[] };

export function readPath(value: unknown): Path {
  const read = fields(value);
  return {
    machine: identity(read["machine"]),
    how: among(["direct", "internet", "none"], read["how"]),
    lastSeen: orNothing(read["lastSeen"], count),
  };
}

export const readStanding = (value: unknown): Standing =>
  typeof value === "string"
    ? among(["fine", "cut", "anotherAccount"], value)
    : { loosensAt: count(fields(value)["loosensAt"]) };

export function readReach(value: unknown): Reach {
  const read = fields(value);
  return {
    server: among(["ok", "noAnswer", "refused"], read["server"]),
    wrongClocks: readMachines(read["wrongClocks"]),
  };
}
