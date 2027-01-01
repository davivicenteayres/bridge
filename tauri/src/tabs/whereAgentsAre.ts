import type { Spoke } from "../ponte/hub.ts";

export type OtherPlace = { name: string; agents: number };

export function whereAgentsAre(
  here: { name: string; has: boolean },
  there: { name: string; has: boolean },
  others: readonly OtherPlace[] = [],
): string {
  const busy = others.filter(({ agents }) => agents > 0);
  const count = Number(here.has) + Number(there.has) + busy.length;
  if (count > 1)
    return others.length === 0
      ? "Seus agentes estão nos dois computadores"
      : `Seus agentes estão em ${count} computadores`;
  const [only] = busy;
  if (only) return `Seus agentes estão em ${only.name}`;
  return here.has
    ? `Seus agentes estão aqui, no ${here.name}`
    : `Seus agentes estão no ${there.name}`;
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
