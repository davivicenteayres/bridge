import type { MacView } from "../mac/macView.ts";
import { agentCount } from "../shell/places.ts";
import type { AccountMachine, System } from "../host/people.ts";
import type { HostView } from "../host/store.ts";
import { clean, NAMELESS, type HostListed } from "../host/words.ts";
import type { Machine } from "../firstOpen/shapes.ts";

export type Spoke = {
  key: string;
  name: string;
  line: string;
  under: string | null;
  isWell: boolean;
  drawn: Machine;
  isLinked: boolean;
  opens: "home" | "panel" | "join";
};

export type Home = {
  name: string;
  drawn: Machine;
  line: string;
  isWell: boolean;
  isLinked: boolean;
};

const looking = { line: "Procurando…", isWell: true, isLinked: false };
const silent = { line: "Não responde agora", isWell: false, isLinked: false };

export function macState(mac: Pick<MacView, "link" | "noAnswer"> | null, agents: number) {
  if (mac === null) return looking;
  if (mac.noAnswer || mac.link !== "live") return silent;
  return { line: agentCount(agents), isWell: true, isLinked: true };
}

const day = new Intl.DateTimeFormat("pt-BR", { day: "numeric", month: "long" });
const hour = new Intl.DateTimeFormat("pt-BR", { hour: "2-digit", minute: "2-digit" });

export function enteredAt(since: number, now: Date): string {
  const at = new Date(since * 1000);
  const isToday = at.toDateString() === now.toDateString();
  return isToday ? `entrou hoje, ${hour.format(at)}` : `entrou em ${day.format(at)}`;
}

export const HOME = "home";
export const SEEN_AROUND = 4;

const aSystem: Record<System, string> = { mac: "Um Mac", windows: "Um Windows", linux: "Um Linux" };
const machineOf: Record<System, Machine> = { mac: "note", windows: "desk", linux: "server" };

const drawnAs = (system: System | null): Machine => (system === null ? "note" : machineOf[system]);

const isNameless = ({ name }: Pick<HostListed, "name">) =>
  name === null || clean(name) === NAMELESS;

export function nameOf({ name, system }: Pick<HostListed, "name" | "system">): string {
  const said = name === null ? NAMELESS : clean(name);
  if (said !== NAMELESS) return said;
  return system === null ? "Outro computador" : aSystem[system];
}

function joined(
  one: HostListed,
  view: Pick<HostView, "lists" | "problems">,
  since: number | null,
  now: Date,
): Spoke {
  const entered = isNameless(one) && since !== null ? enteredAt(since, now) : null;
  const spoke = {
    key: one.machine,
    name: nameOf(one),
    drawn: drawnAs(one.system),
    opens: "panel" as const,
  };
  if (one.waiting) {
    return {
      ...spoke,
      line: "Esperando o primeiro encontro",
      under: "Deixe os dois ligados e com internet",
      isWell: false,
      isLinked: false,
    };
  }
  if (view.problems[one.machine] !== undefined) {
    return {
      ...spoke,
      ...silent,
      under: entered,
    };
  }
  const list = view.lists[one.machine];
  if (list === undefined) return { ...spoke, ...looking, under: entered };
  return {
    ...spoke,
    line: agentCount(list.agents.length),
    under: entered,
    isWell: true,
    isLinked: true,
  };
}

const alone = (machine: AccountMachine, now: Date): Spoke => ({
  key: `account:${machine.number}`,
  name: aSystem[machine.saysItIs],
  line: "Sem ponte",
  under: enteredAt(machine.since, now),
  isWell: true,
  drawn: drawnAs(machine.saysItIs),
  isLinked: false,
  opens: "join",
});

export function spokesOf(
  home: Home | null,
  view: Pick<HostView, "computers" | "lists" | "problems">,
  inTheAccount: readonly AccountMachine[] = [],
  now = new Date(),
): Spoke[] {
  const mine: Spoke[] = home
    ? [
        {
          key: HOME,
          name: home.name,
          line: home.line,
          under: "Na rede de casa",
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
      return joined(one, view, known?.since ?? null, now);
    }),
    ...inTheAccount
      .filter((one) => !one.isYou && !one.isLinkedToYou && !one.isForgotten)
      .map((one) => alone(one, now)),
  ];
}

export function around(spokes: readonly Spoke[]): { seen: Spoke[]; rest: Spoke[]; places: number } {
  const seen = spokes.slice(0, SEEN_AROUND);
  return {
    seen,
    rest: spokes.slice(SEEN_AROUND),
    places: Math.min(SEEN_AROUND, seen.length + 1),
  };
}

export const toldOf = (here: string, spokes: readonly Spoke[]): string =>
  [
    `${here}, este computador, no centro.`,
    ...spokes.map(
      ({ name, line, isLinked }) => `${name}: ${line}${isLinked ? ", com ponte" : ""}.`,
    ),
  ].join(" ");
