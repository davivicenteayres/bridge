import { computerName, type Computer } from "../computer.ts";
import type { Mood, Role } from "../characters/characters.ts";
import { card, moving } from "../words/computers.ts";
import { placeName } from "../words/lists.ts";

export type Agent = {
  id?: string;
  name: string;
  role: Role | null;
  project: string;
  mood: Mood;
  stays?: string;
  session?: string | null;
  inTerminal?: boolean;
};

export type Place = {
  computer: Computer;
  kind: string;
  agents: Agent[];
};

export type Demo = {
  places: Place[];
  presets: { role: Role | null; name: string; model: string; noConfirm: boolean }[];
};

export function other(computer: Computer): Computer {
  return computer === "mac" ? "windows" : "mac";
}

export function placesFrom(demo: Demo, here: Computer | null): Place[] {
  if (!here) return demo.places;
  return demo.places.toSorted((a, b) => Number(b.computer === here) - Number(a.computer === here));
}

export function agentCount(n: number): string {
  return n === 0 ? card.none() : card.agents({ count: n });
}

export function placeCount(agents: Agent[]): string {
  const terminal = agents.filter((agent) => agent.inTerminal).length;
  const away = agents.length - terminal;
  if (terminal === 0) return agentCount(away);
  const open = card.terminals({ total: String(terminal) });
  return away === 0 ? open : `${agentCount(away)} · ${open}`;
}

export function countsLine(places: Place[], here: Computer | null): string {
  const parts = places.map((place) => {
    const where = place.computer === here ? "aqui" : `no ${computerName(place.computer)}`;
    return `${agentCount(place.agents.length)} ${where}`;
  });
  const line = parts.join(", ");
  return `${line.charAt(0).toUpperCase()}${line.slice(1)}.`;
}

export function bringButton(coming: Agent[]): string | null {
  const [first] = coming;
  if (!first) return null;
  return coming.length === 1
    ? moving.here({ agent: first.name })
    : moving.manyHere({ total: String(coming.length) });
}

export function stayLine(agent: Agent, there: Computer): string {
  const why = `${agent.stays ?? ""}.`;
  return moving.stays({ agent: agent.name, computer: placeName(there), why });
}
