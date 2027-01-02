import type { Spoke } from "../ponte/hub.ts";
import { whereAgentsAre as said } from "../words/computers.ts";
import { parking } from "../words/pausing.ts";

export type OtherPlace = { name: string; agents: number };

export function whereAgentsAre(
  here: { name: string; has: boolean },
  there: { name: string; has: boolean },
  others: readonly OtherPlace[] = [],
): string {
  const busy = others.filter(({ agents }) => agents > 0);
  const count = Number(here.has) + Number(there.has) + busy.length;
  if (count > 1) return others.length === 0 ? said.both() : said.many({ count });
  const [only] = busy;
  if (only) return said.only({ computer: only.name });
  return here.has ? said.here({ computer: here.name }) : said.there({ computer: there.name });
}

export function besides(
  here: { name: string; has: boolean },
  others: readonly OtherPlace[],
): string {
  const isNobody = !here.has && others.every(({ agents }) => agents === 0);
  return isNobody ? parking.nobody() : whereAgentsAre(here, { name: "", has: false }, others);
}

export const otherPlaces = (
  spokes: readonly Spoke[],
  lists: Readonly<Record<string, { agents: readonly unknown[] }>>,
  twin: string | null,
): OtherPlace[] =>
  spokes
    .filter(({ key, opens }) => opens === "panel" && key !== twin)
    .map(({ key, name, isWell }) => ({
      name,
      agents: isWell ? (lists[key]?.agents.length ?? 0) : 0,
    }));
