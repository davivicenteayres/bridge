import type { MoveResult } from "./moves.ts";

export type Moved = { name: string; result: MoveResult };

function listed(names: string[], before = ""): string {
  const all = names.map((name) => `${before}${name}`);
  const last = all.pop() ?? "";
  return all.length === 0 ? last : `${all.join(", ")} e ${last}`;
}

const upper = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

export function togetherWords(
  agents: Moved[],
  to: string,
  from: string,
  whyOf: (result: MoveResult) => string,
): { title: string; lines: string[] } {
  const names = (outcome: MoveResult["outcome"]) =>
    agents.filter(({ result }) => result.outcome === outcome).map(({ name }) => name);
  const here = names("done");
  const stayed = names("notTried");
  const only = agents.length === 1 ? agents[0] : undefined;
  const count =
    here.length === 0
      ? `Ninguém chegou no ${to}.`
      : `${here.length === 1 ? "Chegou" : "Chegaram"} ${here.length} de ${agents.length} no ${to}.`;
  const lines = here.length === 0 ? [] : [`Já no ${to}: ${listed(here)}.`];
  for (const { name, result } of agents) {
    if (result.outcome === "done" || result.outcome === "notTried") continue;
    const why = whyOf(result);
    const said = why.endsWith(".") ? why : `${why}.`;
    lines.push(only ? upper(said) : `O ${name} não chegou: ${said}`);
  }
  if (stayed.length > 0)
    lines.push(
      `${upper(listed(stayed, "o "))} não ${stayed.length === 1 ? "saiu" : "saíram"} do ${from}.`,
    );
  return { title: only ? `O ${only.name} não chegou no ${to}.` : count, lines };
}
