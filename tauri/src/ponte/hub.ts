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

export type Home = { name: string; drawn: Machine; line: string; isLinked: boolean };

export const HOME = "home";
export const SEEN_AROUND = 4;

const aSystem: Record<System, string> = { mac: "Um Mac", windows: "Um Windows", linux: "Um Linux" };
const machineOf: Record<System, Machine> = { mac: "note", windows: "desk", linux: "server" };

const drawnAs = (system: System | null): Machine => (system === null ? "note" : machineOf[system]);

export function nameOf({ name, system }: Pick<HostListed, "name" | "system">): string {
  const said = name === null ? NAMELESS : clean(name);
  if (said !== NAMELESS) return said;
  return system === null ? "Outro computador" : aSystem[system];
}

function joined(one: HostListed, view: Pick<HostView, "lists" | "problems">): Spoke {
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
      line: "Não responde agora",
      under: null,
      isWell: false,
      isLinked: false,
    };
  }
  const list = view.lists[one.machine];
  return {
    ...spoke,
    line: list === undefined ? "Com ponte" : agentCount(list.agents.length),
    under: null,
    isWell: true,
    isLinked: true,
  };
}

const alone = (machine: AccountMachine): Spoke => ({
  key: `account:${machine.number}`,
  name: aSystem[machine.saysItIs],
  line: "Sem ponte",
  under: "Está na sua conta",
  isWell: true,
  drawn: drawnAs(machine.saysItIs),
  isLinked: false,
  opens: "join",
});

export function spokesOf(
  home: Home | null,
  view: Pick<HostView, "computers" | "lists" | "problems">,
  inTheAccount: readonly AccountMachine[] = [],
): Spoke[] {
  const mine: Spoke[] = home
    ? [
        {
          key: HOME,
          name: home.name,
          line: home.line,
          under: "Na rede de casa",
          isWell: home.isLinked,
          drawn: home.drawn,
          isLinked: home.isLinked,
          opens: "home",
        },
      ]
    : [];
  return [
    ...mine,
    ...view.computers.map((one) => joined(one, view)),
    ...inTheAccount
      .filter((one) => !one.isYou && !one.isLinkedToYou && !one.isForgotten)
      .map(alone),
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
