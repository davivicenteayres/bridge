import type { MacView } from "../mac/macView.ts";
import { agentCount } from "../shell/places.ts";
import type {
  Account,
  AccountMachine,
  Reach,
  System,
  Standing,
  ToldNames,
} from "../host/people.ts";
import { stopOf } from "../host/stopped.ts";
import type { HostView } from "../host/store.ts";
import { clean, nameless, type HostListed } from "../host/words.ts";
import type { Machine } from "../firstOpen/shapes.ts";
import { staysAwake } from "../words/agents.ts";
import { hub, join } from "../words/joining.ts";
import { clock, day } from "../words/language.ts";
import { list as listed } from "../words/lists.ts";

export type Spoke = {
  key: string;
  name: string;
  line: string;
  under: string | null;
  entered?: string | null;
  isWell: boolean;
  drawn: Machine;
  isLinked: boolean;
  opens: "home" | "panel" | "join";
  tiedTo?: readonly string[];
  tied?: string | null;
};

export type Home = {
  name: string;
  drawn: Machine;
  line: string;
  isWell: boolean;
  isLinked: boolean;
};

const looking = () => ({ line: hub.looking(), isWell: true, isLinked: false });
const silent = () => ({ line: hub.silent(), isWell: false, isLinked: false });

export function macState(mac: Pick<MacView, "link" | "noAnswer"> | null, agents: number) {
  if (mac === null) return looking();
  if (mac.noAnswer || mac.link !== "live") return silent();
  return { line: agentCount(agents), isWell: true, isLinked: true };
}

export function enteredAt(since: number, now: Date, isYours = false): string {
  const at = new Date(since * 1000);
  if (at.toDateString() === now.toDateString()) {
    return isYours ? join.yoursToday({ clock: clock(at) }) : hub.joinedToday({ clock: clock(at) });
  }
  return isYours ? join.yoursOn({ day: day(at) }) : hub.joinedOn({ day: day(at) });
}

export const HOME = "home";
export const SEEN_AROUND = 4;

export const aSystem: Record<System, () => string> = {
  mac: hub.aMac,
  windows: hub.aWindows,
  linux: hub.aLinux,
  unknown: hub.other,
};
const machineOf: Record<System, Machine> = {
  mac: "note",
  windows: "desk",
  linux: "server",
  unknown: "note",
};

export const drawnAs = (system: System | null): Machine =>
  system === null ? "note" : machineOf[system];

const isNameless = ({ name }: Pick<HostListed, "name">) =>
  name === null || clean(name) === nameless();

export function nameOf({ name, system }: Pick<HostListed, "name" | "system">): string {
  const said = name === null ? nameless() : clean(name);
  if (said !== nameless()) return said;
  return (system === null ? hub.other : aSystem[system])();
}

export const isUnnamed = (name: string): boolean =>
  Object.values(aSystem).some((called) => called() === name);

export const enteredOf = (
  name: string,
  since: number | undefined,
  now = new Date(),
): string | null => (since !== undefined && isUnnamed(name) ? enteredAt(since, now) : null);

export function quoted(name: string, since: number | undefined, now: Date): string {
  const entered = enteredOf(name, since, now);
  return entered === null ? `“${name}”` : `“${name}” (${entered})`;
}

export function seenAgo(last: number, now: Date): string {
  const minutes = Math.floor((now.getTime() / 1000 - last) / 60);
  if (minutes < 1) return hub.agoLess();
  if (minutes < 60) return hub.agoMinutes({ count: minutes });
  if (minutes < 24 * 60) return hub.agoHours({ count: Math.floor(minutes / 60) });
  return hub.agoDays({ count: Math.floor(minutes / (24 * 60)) });
}

const ways = { direct: hub.direct, internet: hub.byInternet };

export function reachLines(
  reach: Reach | null,
  computers: readonly Pick<HostListed, "machine" | "name" | "system">[],
  since: Readonly<Record<string, number>> = {},
  now = new Date(),
): string[] {
  if (reach === null) return [];
  const wrong = computers.filter(({ machine }) => reach.wrongClocks.includes(machine));
  return [
    ...(reach.server === "noAnswer" ? [hub.noServer()] : []),
    ...wrong.map((one) => hub.clocks({ name: quoted(nameOf(one), since[one.machine], now) })),
  ];
}

export function standingLine(standing: Standing): string | null {
  if (standing === "fine") return null;
  if (standing === "cut") return hub.noAccount();
  if (standing === "anotherAccount") return hub.otherAccount();
  return hub.until({ day: day(new Date(standing.loosensAt * 1000)) });
}

export const cutWord = (standing: Standing): string | null =>
  standing === "cut" ? hub.enterAccount() : standing === "anotherAccount" ? hub.fromOther() : null;

export function enterWord(
  standing: Standing,
  computers: readonly Pick<HostListed, "machine">[],
): string | null {
  if (standing === "fine" || computers.length === 0) return null;
  return standing === "anotherAccount" ? hub.openProfile() : hub.enter();
}

export const awakeLines = (guests: number): string[] =>
  guests > 0 ? [staysAwake.windows({ count: guests })] : [];

export const pontesLines = (
  standing: Standing,
  reach: Reach | null,
  computers: readonly Pick<HostListed, "machine" | "name" | "system">[],
  since: Readonly<Record<string, number>> = {},
): string[] => {
  const line = computers.length > 0 ? standingLine(standing) : null;
  const isCut = line !== null && cutWord(standing) !== null;
  return [...(line === null ? [] : [line]), ...(isCut ? [] : reachLines(reach, computers, since))];
};

function joined(
  one: HostListed,
  view: Pick<HostView, "lists" | "problems"> & Partial<Pick<HostView, "paths" | "withoutClaude">>,
  since: number | null,
  now: Date,
  cut: string | null,
): Spoke {
  const entered = isNameless(one) && since !== null ? enteredAt(since, now) : null;
  const spoke = {
    key: one.machine,
    name: nameOf(one),
    drawn: drawnAs(one.system),
    opens: "panel" as const,
  };
  if (cut !== null)
    return { ...spoke, line: cut, under: null, entered, isWell: false, isLinked: false };
  if (one.waiting) {
    return {
      ...spoke,
      line: hub.firstMeeting(),
      under: hub.keepBoth(),
      entered,
      isWell: false,
      isLinked: false,
    };
  }
  const path = view.paths?.[one.machine];
  const isLost = path?.how === "none";
  const way = path && path.how !== "none" ? ways[path.how]() : null;
  if (!isLost && view.withoutClaude?.includes(one.machine)) {
    return { ...spoke, line: hub.noClaude(), under: way, entered, isWell: false, isLinked: true };
  }
  if (isLost || view.problems[one.machine] !== undefined) {
    const last = isLost ? path.lastSeen : null;
    return { ...spoke, ...silent(), entered, under: last === null ? null : seenAgo(last, now) };
  }
  const list = view.lists[one.machine];
  if (list === undefined) {
    return way === null
      ? { ...spoke, ...looking(), under: entered }
      : { ...spoke, line: way, under: entered, isWell: true, isLinked: true };
  }
  return {
    ...spoke,
    line: agentCount(list.agents.length),
    under: entered ?? way,
    isWell: true,
    isLinked: true,
  };
}

const alone = (machine: AccountMachine, now: Date, told: string | undefined): Spoke => ({
  key: `account:${machine.number}`,
  name: clean(told ?? "") === nameless() ? aSystem[machine.saysItIs]() : clean(told ?? ""),
  line: hub.noLink(),
  under: enteredAt(machine.since, now),
  isWell: true,
  drawn: drawnAs(machine.saysItIs),
  isLinked: false,
  opens: "join",
});

export function twinOf(
  heard: string | null,
  mine: string | null,
  computers: readonly Pick<HostListed, "machine" | "waiting" | "system">[],
  there: System,
): string | null {
  if (heard === mine) return null;
  const isIt = (one: (typeof computers)[number]) =>
    one.machine === heard && one.system === there && !one.waiting;
  return computers.some(isIt) ? heard : null;
}

type Reaches = Pick<Home, "isWell" | "isLinked">;

export function opensInstead(home: Reaches, twin: Reaches | undefined): boolean {
  return !home.isLinked && twin?.isLinked === true;
}

export function placeOf(chosen: string, twin: string | null, isAway: boolean): string {
  if (twin === null) return chosen;
  if (isAway) return chosen === HOME ? twin : chosen;
  return chosen === twin ? HOME : chosen;
}

export function asOne(all: readonly Spoke[], twin: string | null, isAway: boolean): Spoke[] {
  if (twin === null) return [...all];
  if (!isAway) return all.filter(({ key }) => key !== twin);
  const [same] = all.filter(({ key }) => key === twin);
  return all.flatMap((one) => (one.key === twin ? [] : one.key === HOME && same ? [same] : [one]));
}

export function spokesOf(
  home: Home | null,
  view: Pick<HostView, "computers" | "lists" | "problems"> &
    Partial<Pick<HostView, "paths" | "withoutClaude">> & {
      standing?: Standing;
    },
  inTheAccount: readonly AccountMachine[] = [],
  now = new Date(),
  toldNames: ToldNames = {},
): Spoke[] {
  const mine: Spoke[] = home
    ? [
        {
          key: HOME,
          name: home.name,
          line: home.line,
          under: hub.bySsh(),
          isWell: home.isWell,
          drawn: home.drawn,
          isLinked: home.isLinked,
          opens: "home",
        },
      ]
    : [];
  return [
    ...mine,
    ...view.computers.map((one) => {
      const known = inTheAccount.find(({ machine }) => machine === one.machine);
      const stopped = one.stopped ? stopOf(one.stopped, nameOf(one)).word : null;
      const cut = cutWord(view.standing ?? "fine") ?? stopped;
      return joined(one, view, known?.since ?? null, now, cut);
    }),
    ...inTheAccount
      .filter((one) => !one.isYou && !one.isForgotten)
      .filter((one) => !view.computers.some(({ machine }) => machine === one.machine))
      .map((one) => alone(one, now, toldNames[one.number])),
  ];
}

const MOST_NAMED = 3;

export function tiedLine(names: readonly string[]): string | null {
  const all = names.map((name) =>
    isUnnamed(name) ? name.charAt(0).toLowerCase() + name.slice(1) : name,
  );
  if (all.length === 0) return null;
  return all.length > MOST_NAMED
    ? hub.tiedMore({
        names: all.slice(0, MOST_NAMED - 1).join(", "),
        more: String(all.length - MOST_NAMED + 1),
      })
    : hub.tied({ names: listed(all) });
}

export function withTies(
  spokes: readonly Spoke[],
  account: Pick<Account, "links" | "machines"> | null,
  twin: string | null,
): Spoke[] {
  const named = new Map(spokes.map(({ key, name }) => [key, name]));
  const keys = new Map(
    (account?.machines ?? []).map(({ number, machine }) => {
      const key = machine !== null && !named.has(machine) && machine === twin ? HOME : machine;
      return [number, key ?? `account:${number}`];
    }),
  );
  const pairs = (account?.links ?? []).map((link) => link.map((number) => keys.get(number)));
  return spokes.map((spoke) => {
    const tiedTo = pairs.flatMap(([from, to]) => {
      const other = from === spoke.key ? to : to === spoke.key ? from : undefined;
      return other !== undefined && other !== spoke.key && named.has(other) ? [other] : [];
    });
    const tied = tiedLine(tiedTo.map((key) => named.get(key) ?? ""));
    const line = spoke.opens === "join" && tied !== null ? tied : spoke.line;
    return { ...spoke, tiedTo, tied, line };
  });
}

export function around(spokes: readonly Spoke[]): { seen: Spoke[]; rest: Spoke[]; places: number } {
  const seen = spokes.slice(0, SEEN_AROUND);
  return {
    seen,
    rest: spokes.slice(SEEN_AROUND),
    places: Math.min(SEEN_AROUND, seen.length + 1),
  };
}
