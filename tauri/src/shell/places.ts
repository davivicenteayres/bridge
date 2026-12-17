import { computerName, type Computer } from "../computer.ts";
import type { Mood, Role } from "../characters/characters.ts";

export type Agent = {
  name: string;
  role: Role | null;
  project: string;
  task: string | null;
  mood: Mood;
  stays?: string;
  session?: string | null;
};

export type Place = {
  computer: Computer;
  kind: string;
  agents: Agent[];
};

export type Request = { who: string; what: string };

export type Demo = {
  places: Place[];
  requests: Request[];
  history: { what: string; when: string; tint?: "green" | "red" }[];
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
  if (n === 0) return "nenhum agente";
  return n === 1 ? "1 agente" : `${n} agentes`;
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
  return coming.length === 1 ? `Trazer o ${first.name} pra cá` : `Trazer ${coming.length} pra cá`;
}

export function stayLine(agent: Agent, there: Computer): string {
  return `O ${agent.name} fica no ${computerName(there)}: ${agent.stays ?? ""}.`;
}
