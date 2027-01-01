import { expect, test } from "bun:test";
import { demoDesk, readEvent } from "../host/desk.ts";
import { readStanding, type Path, type Reach } from "../host/people.ts";
import { HostStore } from "../host/store.ts";
import { stopOf } from "../host/stopped.ts";
import { readComputers, stops as allStops, type HostListed } from "../host/words.ts";
import {
  awakeLines,
  pontesLines,
  enterWord,
  reachLines,
  seenAgo,
  spokesOf,
  standingLine,
} from "./hub.ts";
import stops from "../../../Tests/shared/stopped.json" with { type: "json" };
import standings from "../../../Tests/shared/standing.json" with { type: "json" };

const machine = "02".repeat(32);
const torre: HostListed = {
  machine,
  name: "Torre",
  system: "linux",
  controls: false,
  waiting: false,
};
const now = new Date(1_000_000_000);
const list = { agents: [], leftOut: 0, presets: [], projects: [], lastMessages: [] };

const spoke = (how: Path["how"], answers: boolean, lastSeen: number | null = null) =>
  spokesOf(
    null,
    {
      computers: [torre],
      lists: answers ? { [machine]: list } : {},
      problems: {},
      paths: { [machine]: { machine, how, lastSeen } },
    },
    [],
    now,
  )[0];

test("the way is said below, and a lost computer says when it was last seen", () => {
  expect(spoke("direct", true)).toMatchObject({
    line: "nenhum agente",
    under: "Ligado direto",
    isLinked: true,
  });
  expect(spoke("internet", false)).toMatchObject({
    line: "Ligado pela internet",
    under: null,
    isLinked: true,
  });
  expect(spoke("none", true, 1_000_000 - 3 * 3600)).toMatchObject({
    line: "Não responde agora",
    under: "Visto há 3 horas",
    isLinked: false,
  });
  expect([0, 60, 86_400].map((ago) => seenAgo(1_000_000 - ago, now))).toEqual([
    "Visto há menos de 1 minuto",
    "Visto há 1 minuto",
    "Visto há 1 dia",
  ]);
});

test("a lost computer without a name still says when it entered, for the notice names it so", () => {
  const since = now.getTime() / 1000 - 40 * 86_400;
  const account = { number: 2, since, saysItIs: "linux" as const, machine, isYou: false };
  const rest = { isLinkedToYou: true, isLoose: false, isForgotten: false, enteredByCode: false };
  const paths = { [machine]: { machine, how: "none" as const, lastSeen: null } };
  const view = { computers: [{ ...torre, name: null }], lists: {}, problems: {}, paths };
  const [lost] = spokesOf(null, view, [{ ...account, ...rest }], now);
  expect(lost).toMatchObject({ name: "Um Linux", under: null });
  expect(lost?.entered).toStartWith("entrou em ");
});

test("clocks that disagree blame neither computer, and a server that answers says nothing", () => {
  const read = readEvent({ reach: { server: "noAnswer", wrongClocks: [machine] } });
  const reach = read?.kind === "reach" ? read.reach : null;
  expect(reachLines(reach, [torre])).toEqual([
    "Sem ligação com o servidor. Confira a internet. Enquanto isso, os seus computadores continuam se achando, menos o que mudar de rede.",
    "A hora deste computador e a de “Torre” não batem. Acerte os dois relógios para eles se ligarem.",
  ]);
  expect(reachLines({ server: "ok", wrongClocks: [] }, [torre])).toEqual([]);
  expect(readEvent({ path: { machine, how: "none", lastSeen: null } })).toEqual({
    kind: "path",
    path: { machine, how: "none", lastSeen: null },
  });
});

test("a silent server never puts out a direct way", () => {
  const store = new HostStore(demoDesk());
  store.hear({ kind: "computers", all: [torre] });
  store.hear({ kind: "path", path: { machine, how: "direct", lastSeen: null } });
  store.hear({ kind: "reach", reach: { server: "noAnswer", wrongClocks: [] } });
  const [seen] = spokesOf(null, store.read());
  expect(seen).toMatchObject({ line: "Ligado direto", isWell: true, isLinked: true });
});

test("the host knows when the bridge tab is in sight, and a closed host leaves no way behind", () => {
  const told: boolean[] = [];
  const store = new HostStore({
    ...demoDesk(),
    watched: (isWatched) => {
      told.push(isWatched);
      return Promise.resolve();
    },
  });
  let isHidden = false;
  const turned: (() => void)[] = [];
  const stop = store.watchAll(
    {
      hidden: () => isHidden,
      onChange: (then) => {
        turned.push(then);
        return () => {};
      },
    },
    { soon: () => () => {}, every: () => () => {} },
  );
  isHidden = true;
  for (const turn of turned) turn();
  isHidden = false;
  for (const turn of turned) turn();
  stop();
  expect(told).toEqual([true, false, true, false]);
  store.hear({ kind: "path", path: { machine, how: "direct", lastSeen: null } });
  expect(store.read().paths[machine]?.how).toBe("direct");
  store.hear({ kind: "closed", left: [] });
  expect(store.read().paths).toEqual({});
});

test("a computer without the account says so, in the same words as the other app", () => {
  const paths = { [machine]: { machine, how: "none" as const, lastSeen: 0 } };
  const view = {
    computers: [torre],
    lists: { [machine]: list },
    problems: { [machine]: "x" },
    paths,
  };
  const noAnswer: Reach = { server: "noAnswer", wrongClocks: [] };
  for (const { standing: said, line, word, enter } of standings) {
    const standing = readStanding(said);
    expect(standingLine(standing)).toBe(line);
    const [seen] = spokesOf(null, { ...view, standing }, [], now);
    expect(seen).toMatchObject({ line: word ?? "Não responde agora", isLinked: false });
    if (word !== null) expect(seen?.under).toBeNull();
    const about = pontesLines(standing, noAnswer, [torre]);
    expect(about.filter((one) => one !== line)).toHaveLength(word === null ? 1 : 0);
    expect(about).toHaveLength((line === null ? 0 : 1) + (word === null ? 1 : 0));
    expect(pontesLines(standing, null, [])).toEqual([]);
    expect(enterWord(standing, [torre])).toBe(enter);
    expect(enterWord(standing, [])).toBeNull();
  }
});

test("uma ponte parada diz porquê na roda e no cartão, com as mesmas palavras nos dois apps", () => {
  expect(stops.map(({ stopped }) => stopped as string)).toEqual([...allStops]);
  for (const { stopped: said, ...words } of stops) {
    const [read] = readComputers([{ ...torre, name: "Servidor", vouched: [], stopped: said }]);
    if (!read?.stopped) throw new Error(`${said} was not read`);
    expect(stopOf(read.stopped, "Servidor")).toEqual(words);
    const view = { computers: [read], lists: { [machine]: list }, problems: {} };
    const paths = { [machine]: { machine, how: "direct" as const, lastSeen: null } };
    const [seen] = spokesOf(null, { ...view, paths }, [], now);
    expect(seen).toMatchObject({ line: words.word, under: null, isLinked: false, isWell: false });
  }
});

test("the line of staying awake shows only with somebody from elsewhere, and says what it cannot do", () => {
  expect(awakeLines(0)).toEqual([]);
  for (const count of [1, 3]) {
    const [line] = awakeLines(count);
    expect(line).toStartWith(`${count} agente`);
    expect(line).toContain("na tomada");
    expect(line).toContain("fechar a tampa, ele dorme");
  }
});
