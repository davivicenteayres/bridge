import { Channel, invoke } from "@tauri-apps/api/core";
import {
  isMove,
  machineOf,
  readComputers,
  readMoved,
  readNews,
  wireOf,
  fields,
  text as wordIn,
  type Ended,
  type HostList,
  type HostListed,
  type Moved,
  type News,
  type Request,
  type Stuck,
  type Unasked,
  type ClaudeLine,
  type OrdersAsked,
  type HostCode,
  isLook,
} from "./words.ts";
import { readUsed, type Used } from "./uses.ts";
import {
  readAccountNews,
  readForgotten,
  readToldNames,
  readGone,
  readForgotYou,
  type ForgotYou,
  readPath,
  readReach,
  readStanding,
  readVouchAsked,
  readUnopened,
  readYou,
  type Path,
  type Reach,
  wireOfAccount,
  type AccountNews,
  type AccountRequest,
  type Forgotten,
  type ToldNames,
  type Gone,
  type Unopened,
  type Standing,
  type VouchAsked,
  type You,
} from "./people.ts";

export type HostEvent =
  | { kind: "ready" }
  | { kind: "news"; errand: number; what: News }
  | { kind: "account"; errand: number; what: AccountNews }
  | { kind: "opens"; errand: number }
  | { kind: "pageRefused"; errand: number }
  | { kind: "toldNames"; names: ToldNames }
  | { kind: "forgotten"; all: Forgotten[] }
  | { kind: "path"; path: Path }
  | { kind: "reach"; reach: Reach }
  | { kind: "forgotYou"; by: ForgotYou[] }
  | { kind: "gone"; all: Gone[] }
  | { kind: "standing"; standing: Standing }
  | { kind: "vouchAsked"; all: VouchAsked[] }
  | { kind: "guests"; count: number }
  | { kind: "used"; used: Used }
  | { kind: "showsUse"; machine: string }
  | { kind: "you"; you: You }
  | { kind: "accountPhoto"; photo: Unopened }
  | { kind: "crosses"; errand: number; crossing: string }
  | { kind: "confirming"; errand: number; isOpen: boolean }
  | { kind: "settled"; crossing: string; how: Moved }
  | { kind: "computers"; all: HostListed[] }
  | { kind: "closed"; left: number[] };

export type HostDesk = {
  watch: (on: (event: HostEvent) => void) => Promise<void>;
  number: () => Promise<number>;
  ask: (request: Request, errand: number) => Promise<Unasked | null>;
  cancel: (errand: number) => Promise<void>;
  askAccount: (request: AccountRequest, errand: number) => Promise<Unasked | null>;
  typed: (errand: number, number: string) => Promise<boolean>;
  goesOn: (errand: number) => Promise<void>;
  watched: (isWatched: boolean) => Promise<void>;
  inSight: (isInSight: boolean) => Promise<void>;
  openedPhoto: (number: number, pixels: string | null) => Promise<void>;
};

const isNumber = (value: unknown): value is number =>
  typeof value === "number" && Number.isSafeInteger(value);

export function readEvent(value: unknown): HostEvent | null {
  if (value === "ready") return { kind: "ready" };
  if (typeof value !== "object" || value === null) return null;
  const [name, inside] = Object.entries(value)[0] ?? [];
  if (name === "standing") {
    try {
      return { kind: "standing", standing: readStanding(inside) };
    } catch {
      return null;
    }
  }
  if (typeof inside !== "object" || inside === null) return null;
  const { errand, crossing, what, how, isOpen, left } = inside as Record<string, unknown>;
  try {
    switch (name) {
      case "news":
        return isNumber(errand) ? newsOf(errand, what) : null;
      case "opens":
        return isNumber(errand) ? { kind: "opens", errand } : null;
      case "pageRefused":
        return isNumber(errand) ? { kind: "pageRefused", errand } : null;
      case "toldNames":
        return { kind: "toldNames", names: readToldNames(inside) };
      case "forgotten":
        return { kind: "forgotten", all: readForgotten(inside) };
      case "vouchAsked":
        return { kind: "vouchAsked", all: readVouchAsked(inside) };
      case "guests":
        return isNumber(inside) ? { kind: "guests", count: inside } : null;
      case "used":
        return { kind: "used", used: readUsed(inside) };
      case "showsUse":
        return { kind: "showsUse", machine: wordIn(fields(inside)["machine"]) };
      case "path":
        return { kind: "path", path: readPath(inside) };
      case "reach":
        return { kind: "reach", reach: readReach(inside) };
      case "forgotYou":
        return { kind: "forgotYou", by: readForgotYou(inside) };
      case "gone":
        return { kind: "gone", all: readGone(inside) };
      case "you":
        return { kind: "you", you: readYou(inside) };
      case "accountPhoto":
        return { kind: "accountPhoto", photo: readUnopened(inside) };
      case "crosses":
        return isNumber(errand) && typeof crossing === "string"
          ? { kind: "crosses", errand, crossing }
          : null;
      case "confirming":
        return isNumber(errand) && typeof isOpen === "boolean"
          ? { kind: "confirming", errand, isOpen }
          : null;
      case "settled":
        return typeof crossing === "string"
          ? { kind: "settled", crossing, how: readMoved(how) }
          : null;
      case "computers":
        return { kind: "computers", all: readComputers(inside) };
      case "closed":
        return Array.isArray(left) ? { kind: "closed", left: left.filter(isNumber) } : null;
      default:
        return null;
    }
  } catch {
    // Um fim que esta tela não conhece ainda é um fim: o pedido não pode ficar à espera para sempre.
    return name === "news" && isNumber(errand) && isEnd(what)
      ? { kind: "news", errand, what: { ended: "unsure" } }
      : null;
  }
}

function newsOf(errand: number, what: unknown): HostEvent {
  try {
    return { kind: "news", errand, what: readNews(what) };
  } catch {
    return { kind: "account", errand, what: readAccountNews(what) };
  }
}

const isEnd = (what: unknown) => typeof what === "object" && what !== null && "ended" in what;

const unaskedWords: readonly Unasked[] = ["notOpen", "nothingKept", "tooLong", "alreadyAsked"];

async function askHost(what: unknown, errand: number): Promise<Unasked | null> {
  try {
    await invoke("host_ask", { errand, what });
    return null;
  } catch (why) {
    return unaskedWords.find((word) => word === why) ?? "notOpen";
  }
}

export const coreDesk: HostDesk = {
  watch: async (on) => {
    const onEvent = new Channel<unknown>((message) => {
      const event = readEvent(message);
      if (event) on(event);
    });
    await invoke("host_watch", { onEvent });
  },
  number: () => invoke<number>("host_number"),
  ask: (request, errand) => askHost(wireOf(request), errand),
  cancel: (errand) => invoke("host_cancel", { errand }),
  askAccount: (request, errand) => askHost(wireOfAccount(request), errand),
  typed: (errand, number) =>
    invoke("host_typed", { errand, number }).then(
      () => true,
      () => false,
    ),
  goesOn: (errand) => invoke("host_goes_on", { errand }),
  watched: (isWatched) => invoke("host_watched", { isWatched }),
  inSight: (isInSight) => invoke("host_in_sight", { isInSight }),
  openedPhoto: (number, pixels) => invoke("host_opened_photo", { number, pixels }),
};

const agentOf = (
  id: string,
  name: string,
  project: string,
  shown: HostList["agents"][number]["shown"],
  inTerminal = false,
) => ({
  kind: "claude" as const,
  id,
  name,
  project,
  shown,
  inTerminal,
  canStop: !inTerminal,
  messagesWaiting: shown === "working" ? 1 : 0,
  isMoving: false,
});

export const demoList: HostList = {
  agents: [
    agentOf("1", "web-server-b1", "web-server", "working"),
    agentOf("2", "web-server-rev", "web-server", "waiting"),
    agentOf("3", "docs-b2", "docs", "needsYou"),
    agentOf("4", "docs-notes", "docs", "waiting", true),
  ],
  presets: [
    { kind: "claude", id: "builder", name: "Builder", skipsPermissions: true },
    { kind: "claude", id: "reviewer", name: "Reviewer", skipsPermissions: false },
  ],
  projects: ["docs", "web-server"],
};

const farList: HostList = {
  ...demoList,
  agents: [
    agentOf("5", "docs-b1", "docs", "waiting"),
    agentOf("6", "side-project-rev", "side-project", "working"),
  ],
  projects: ["docs", "side-project"],
};

const sleep = (ms: number) =>
  new Promise<void>((done) => {
    setTimeout(done, ms);
  });

const unheard: (event: HostEvent) => void = () => {};

const demoCode: HostCode = {
  branch: "main",
  seen: "ab".repeat(20),
  new: ["docs/plan.md"],
  moreNew: 0,
  others: 2,
  folder: "side-project",
  someoneElse: false,
  through: [],
};
const demoLines = (sign: ClaudeLine["sign"], ...texts: string[]) =>
  texts.map((text) => ({ sign, text }));
const demoOrders: OrdersAsked = {
  secondsLeft: 600,
  changes: [
    {
      path: ".claude/settings.json",
      kind: "edited",
      lines: [
        ...demoLines("skips", ""),
        ...demoLines("stays", '  "permissions": {', '    "allow": ['),
        ...demoLines("goes", '      "Read"'),
        ...demoLines("comes", '      "Read",', '      "Bash(make test)"'),
        ...demoLines("stays", "    ]", "  }"),
      ],
      come: 2,
      go: 1,
      isCut: false,
    },
    {
      path: ".mcp.json",
      kind: "added",
      lines: demoLines(
        "comes",
        "{",
        '  "mcpServers": { "notes": { "command": "notes-mcp" } }',
        "}",
      ),
      come: 3,
      go: 0,
      isCut: false,
    },
  ],
};
const demoBig = 180 * 1024 * 1024;
const ago = (minutes: number) => Math.floor(Date.now() / 1000) - minutes * 60;

const demoTwo = (here: number, there: number) => ({
  here: { changed: ago(here), messages: 3 },
  there: { changed: ago(there), messages: 1 },
});

const demoStuck: readonly Stuck[] = (
  ["turnOn", "turnOnAnyway", "cancel", "choose", "takeBack"] as const
).map((may, at) => ({
  crossing: `${at + 1}`.repeat(32),
  machine: "02".repeat(32),
  agent: `${at + 1}`,
  name: ["docs-1", "web-server-b1", "side-project-b1", "docs-b2", "docs-3"][at] ?? null,
  may,
  two: may === "choose" ? demoTwo(12, 95) : may === "takeBack" ? demoTwo(200, 130) : null,
}));

export function demoDesk(
  pause: (ms: number) => Promise<void> = sleep,
  shows:
    | "stuck"
    | "big"
    | "box"
    | "orders"
    | "noClaude"
    | "nobody"
    | "silent"
    | "film"
    | null = null,
  arrived: (agent: HostList["agents"][number], preset: string) => void = () => {},
): HostDesk {
  let stuck = shows === "stuck" ? demoStuck : [];
  let unreadable = shows === "stuck" ? 2 : 0;
  const waits = new Map<number, () => void>();
  const unstuck = (crossing: string) => {
    stuck = stuck.filter((one) => one.crossing !== crossing);
  };
  let tell = unheard;
  let last = 0;
  const lists = new Map<string | null, HostList>();
  const start = (on: string | null): HostList => {
    if (shows === "nobody") return { ...demoList, agents: [] };
    return shows === "film" && on?.startsWith("07") ? farList : demoList;
  };
  const knownOn = (on: string | null) => lists.get(on) ?? start(on);
  const going = new Set<number>();
  let hasAnswered = false;
  const happens = (request: Request): Ended => {
    const on = machineOf(request);
    const known = knownOn(on);
    const without = (gone: string) =>
      lists.set(on, { ...known, agents: known.agents.filter((agent) => agent.id !== gone) });
    switch (request.kind) {
      case "agents":
        if (shows === "silent" && hasAnswered) return "noRoad";
        hasAnswered = true;
        return shows === "noClaude" ? { refused: "noClaudeOnServer" } : { agents: known };
      case "stop":
        without(request.agent);
        return { stopped: { stillListed: false } };
      case "bringHere": {
        const gone = known.agents.find(({ id }) => id === request.agent);
        if (gone) arrived({ ...gone, name: request.landing.name }, request.landing.preset);
        without(request.agent);
        return { moved: { arrived: "awake" } };
      }
      case "sendAway":
        return { moved: shows === "box" ? { stayed: "boxFailed" } : { arrived: "awake" } };
      case "open":
        return { opened: { name: request.opening.name, withoutReading: false, seen: "running" } };
      case "say":
        lists.set(on, {
          ...known,
          agents: known.agents.map((one) =>
            one.id === request.agent ? { ...one, shown: "working" } : one,
          ),
        });
        return { said: "delivered" };
      case "code":
        return { code: demoCode };
      case "sawKeptAside":
      case "crossings":
        return {
          crossings: [],
          stuck: [...stuck],
          unreadable,
          kept: [],
        };
      case "choose":
      case "turnOnHere":
        unstuck(request.crossing);
        return { here: "back" };
      case "cancelComing":
        unstuck(request.crossing);
        return { here: "neverArrives" };
      case "setUnreadableAside":
        unreadable = 0;
        return { setAside: 2 };
    }
  };
  const end = (errand: number, ended: () => Ended) => {
    if (going.delete(errand)) tell({ kind: "news", errand, what: { ended: ended() } });
  };
  const play = async (request: Request, errand: number) => {
    if (!isLook(request)) await pause(1000);
    if (shows === "big" && isMove(request) && going.has(errand)) {
      const said = new Promise<void>((go) => waits.set(errand, go));
      tell({ kind: "news", errand, what: { isBig: { bytes: demoBig, slowUntil: null } } });
      await said;
    }
    if (shows === "orders" && isMove(request) && going.has(errand)) {
      const said = new Promise<void>((go) => waits.set(errand, go));
      tell({ kind: "news", errand, what: { ordersClaude: demoOrders } });
      await said;
    }
    const steps = shows === "box" ? 0 : 10;
    for (let at = 1; isMove(request) && at <= steps && going.has(errand); at += 1) {
      tell({ kind: "news", errand, what: { goes: { at, of: 10 } } });
      await pause(600);
    }
    end(errand, () => happens(request));
  };
  return {
    watch: (on) => {
      tell = on;
      return Promise.resolve();
    },
    number: () => Promise.resolve((last += 1)),
    ask: (request, errand) => {
      going.add(errand);
      void play(request, errand);
      return Promise.resolve(null);
    },
    askAccount: () => Promise.resolve("nothingKept"),
    typed: () => Promise.resolve(false),
    goesOn: (errand) => {
      waits.get(errand)?.();
      return Promise.resolve();
    },
    watched: () => Promise.resolve(),
    inSight: () => Promise.resolve(),
    openedPhoto: () => Promise.resolve(),
    cancel: (errand) => {
      end(errand, () => "cancelled");
      return Promise.resolve();
    },
  };
}
