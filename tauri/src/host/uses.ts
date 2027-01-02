import { running } from "../history/history.ts";
import { times as moments } from "../words/history.ts";
import { usedHoles, usedLines, usedWent, usedWhat } from "../words/uses.ts";
import { among, clean, count, fields, flag, list, text } from "./words.ts";

const whats = ["opened", "stopped", "wrote", "took", "brought", "sawCode"] as const;
const roads = ["direct", "internet"] as const;
const wents = ["unknown", "done", "notDone", "refused"] as const;

export type Times = {
  what: (typeof whats)[number];
  road: (typeof roads)[number];
  went: (typeof wents)[number];
  first: number;
  last: number;
  count: number;
};

export type Used = {
  machine: string;
  name: string | null;
  times: readonly Times[];
  cut: number | null;
  lost: number | null;
  unread: number | null;
};

const moment = (at: unknown): number | null => (at === null ? null : count(at));

export function readUsed(value: unknown): Used {
  const read = fields(value);
  flag(read["owesNotice"]);
  return {
    machine: text(read["machine"]),
    name: read["name"] === null ? null : text(read["name"]),
    times: list(read["times"]).map((told) => {
      const time = fields(told);
      return {
        what: among(whats, time["what"]),
        road: among(roads, time["road"]),
        went: among(wents, time["went"]),
        first: count(time["first"]),
        last: count(time["last"]),
        count: count(time["count"]),
      };
    }),
    cut: moment(read["cut"]),
    lost: moment(read["lost"]),
    unread: moment(read["unread"]),
  };
}

export function ago(at: number, now: Date): string {
  const seconds = Math.floor(now.getTime() / 1000) - at;
  if (seconds < 5) return moments.justNow();
  return moments.ago({ time: seconds < 60 ? `${seconds} s` : running(seconds) });
}

export const holesOf = (used: Used, now: Date): string[] => [
  ...(used.cut === null ? [] : [usedHoles.cut()]),
  ...(used.lost === null ? [] : [usedHoles.lost({ when: ago(used.lost, now) })]),
  ...(used.unread === null ? [] : [usedHoles.unread({ when: ago(used.unread, now) })]),
];

export function usedLine(used: Used, now: Date): string | null {
  const done = used.times.find(({ went }) => went === "done" || went === "unknown");
  if (done) return usedLines.usedAgo({ when: ago(done.last, now) });
  const tried = used.times[0];
  if (tried) return usedLines.triedAgo({ when: ago(tried.last, now) });
  return holesOf(used, now)[0] ?? null;
}

export const whatOf = (done: Times): string =>
  done.count > 1
    ? `${usedWhat[done.what]()} · ${usedLines.times({ count: done.count })}`
    : usedWhat[done.what]();

export const howOf = ({ road, went }: Times): string =>
  `${usedLines[road]()} · ${usedWent[went]()}`;

export const calledOf = (used: Used, listed: string | null, another: string): string =>
  clean(listed ?? used.name ?? another);
