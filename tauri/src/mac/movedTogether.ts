import { movedTogether as said } from "../words/computers.ts";
import { list, placeOf, subject } from "../words/lists.ts";
import type { MoveResult } from "./moves.ts";

export type Moved = { name: string; result: MoveResult };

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
  const computer = placeOf(to);
  const count =
    here.length === 0
      ? said.nobody({ computer })
      : said.some({ count: here.length, total: String(agents.length), computer });
  const lines = here.length === 0 ? [] : [said.already({ computer, who: list(here) })];
  for (const { name, result } of agents) {
    if (result.outcome === "done" || result.outcome === "notTried") continue;
    const why = whyOf(result);
    const reason = why.endsWith(".") ? why : `${why}.`;
    lines.push(only ? upper(reason) : said.failed({ agent: name, why: reason }));
  }
  if (stayed.length > 0) {
    const named = { who: subject(stayed), computer: placeOf(from) };
    lines.push(stayed.length === 1 ? said.stayedOne(named) : said.stayedMany(named));
  }
  return { title: only ? said.onlyOne({ agent: only.name, computer }) : count, lines };
}
