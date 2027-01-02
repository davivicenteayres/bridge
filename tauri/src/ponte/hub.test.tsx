import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AccountMachine } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { demoList } from "../host/desk.ts";
import { unlinked as unlinkedMac } from "../mac/macView.ts";
import { ponteHeading } from "../tabs/ponteHeading.ts";
import tiedLines from "../../../Tests/shared/tied-lines.json";
import { hubLayers } from "./drawing.ts";
import {
  around,
  enteredAt,
  HOME,
  macState,
  asOne,
  nameOf,
  opensInstead,
  placeOf,
  twinOf,
  withTies,
  tiedLine,
  spokesOf,
  type Home,
  type Spoke,
} from "./hub.ts";
import { demoDesk } from "../host/desk.ts";
import { HostStore, type Doing } from "../host/store.ts";
import { AlsoInTheAccount } from "./Forget.tsx";
import { Hub, OwnButton } from "./Hub.tsx";

const home: Home = { name: "Mac", drawn: "note", line: "1 agente", isWell: true, isLinked: true };
const one = (at: number, rest: Partial<HostListed> = {}): HostListed => ({
  machine: `0${at}`.repeat(32),
  name: `Um ${at}`,
  system: "linux",
  controls: false,
  waiting: false,
  ...rest,
});
const inAccount = (number: number, rest: Partial<AccountMachine> = {}): AccountMachine => ({
  number,
  since: 0,
  saysItIs: "windows",
  machine: null,
  isYou: false,
  isLinkedToYou: false,
  isLoose: false,
  isForgotten: false,
  enteredByCode: false,
  ...rest,
});
const secondsAt = (...when: [number, number, number, number, number]) =>
  new Date(...when).getTime() / 1000;
const quiet = { lists: {}, problems: {} };
const spokesFor = (many: number) =>
  spokesOf(null, { ...quiet, computers: Array.from({ length: many }, (_, at) => one(at)) });
const bridgesDrawn = (spokes: Spoke[]) =>
  hubLayers("desk", spokes, 4, HOME, 0, true)
    .flatMap(({ alpha, shapes }) => shapes.map((shape) => ({ alpha, shape })))
    .flatMap(({ alpha, shape }) =>
      shape.kind === "lines"
        ? [`${alpha} ${shape.stroke.kind === "line" ? shape.stroke.start : ""}`]
        : [],
    )
    .filter((drawn, at, all) => all.indexOf(drawn) === at);

test("the home computer comes first and opens today's bridge", () => {
  const spokes = spokesOf(home, { ...quiet, computers: [one(1)] });
  expect(spokes.map(({ key, opens }) => [key, opens])).toEqual([
    [HOME, "home"],
    [one(1).machine, "panel"],
  ]);
});

test("a bridge is drawn only where there is one to use", () => {
  const { machine } = one(1);
  const seen = (rest: Partial<HostListed>, view = {}) =>
    spokesOf(null, { ...quiet, ...view, computers: [one(1, rest)] })[0];
  expect(seen({})).toMatchObject({ line: "Procurando…", isLinked: false });
  expect(seen({}, { lists: { [machine]: demoList } })).toMatchObject({
    line: "4 agentes",
    isLinked: true,
  });
  expect(seen({ waiting: true })).toMatchObject({
    line: "Esperando o primeiro encontro",
    isLinked: false,
  });
  expect(seen({}, { lists: { [machine]: demoList }, problems: { [machine]: "x" } })).toMatchObject({
    line: "Não responde agora",
    isLinked: false,
  });
  const answered = { problems: { [machine]: "x" }, withoutClaude: [machine] };
  expect(seen({}, answered)).toMatchObject({
    line: "Falta o Claude",
    isWell: false,
    isLinked: true,
  });
});

test("a computer without a name says what it is", () => {
  expect(nameOf({ name: null, system: "mac" })).toBe("Um Mac");
  expect(nameOf({ name: null, system: null })).toBe("Outro computador");
  expect(nameOf({ name: "\u202e", system: "windows" })).toBe("Um Windows");
  expect(nameOf({ name: "Torre", system: null })).toBe("Torre");
});

test("only the account's computers that still have no bridge offer to join", () => {
  const spokes = spokesOf(null, { ...quiet, computers: [one(1)] }, [
    inAccount(1, { isYou: true }),
    inAccount(2, { isLinkedToYou: true, machine: one(1).machine }),
    inAccount(3, { isForgotten: true }),
    inAccount(4),
    inAccount(5, { isLinkedToYou: true, machine: null }),
  ]);
  expect(spokes.map(({ key, opens }) => [key, opens])).toEqual([
    [one(1).machine, "panel"],
    ["account:4", "join"],
    ["account:5", "join"],
  ]);
});

test("four computers go around and the others under them, always with room to join", () => {
  expect([0, 1, 3, 4, 6].map((many) => around(spokesFor(many)).places)).toEqual([1, 2, 4, 4, 4]);
  expect(around(spokesFor(6)).rest.length).toBe(2);
  for (const many of [0, 1, 3, 4, 6]) {
    const drawn = renderToStaticMarkup(
      <Hub
        here={{ name: "Windows", line: "você está aqui", drawn: "desk" }}
        spokes={spokesFor(many)}
        chosen={one(0).machine}
        onChoose={() => undefined}
        onJoin={() => undefined}
      />,
    );
    expect(drawn.split("Juntar computador").length).toBe(2);
    expect(drawn.split('aria-pressed="true"').length).toBe(many === 0 ? 1 : 2);
  }
});

test("a joined computer keeps its bridge, gray while it is not answering", () => {
  const { machine } = one(1);
  const drawn = (rest: Partial<HostListed>, view = {}) =>
    bridgesDrawn(spokesOf(null, { ...quiet, ...view, computers: [one(1, rest)] }));
  const lists = { [machine]: demoList };
  expect(drawn({}, { lists })).toEqual(["1 live"]);
  expect(drawn({})).toEqual(["0.5 ring"]);
  expect(drawn({}, { lists, problems: { [machine]: "x" } })).toEqual(["0.5 ring"]);
  expect(drawn({ waiting: true })).toEqual(["0.5 ring"]);
  expect(bridgesDrawn(spokesOf(null, { ...quiet, computers: [] }, [inAccount(4)]))).toEqual([]);
  expect(bridgesDrawn([])).toEqual([]);
});

test("the bridge to the Mac is lit only while the title has the Mac answering", () => {
  const live = { ...unlinkedMac, link: "live" } as const;
  for (const [mac, line, isLinked] of [
    [null, "Procurando…", false],
    [unlinkedMac, "Não responde agora", false],
    [{ ...live, link: "stale" }, "Não responde agora", false],
    [{ ...live, noAnswer: true }, "Não responde agora", false],
    [live, "2 agentes", true],
  ] as const) {
    expect(macState(mac, 2)).toMatchObject({ line, isLinked });
    const { title } = ponteHeading({
      mac,
      free: false,
      bringing: null,
      coming: 0,
      here: 0,
      there: 0,
    });
    expect(/Procurando|não respond/.test(title)).toBe(!isLinked);
  }
});

test("two computers without a name are told apart by when they entered", () => {
  const now = new Date(2026, 11, 30, 15, 0);
  const today = secondsAt(2026, 11, 30, 14, 20);
  const spokes = spokesOf(
    null,
    { ...quiet, computers: [one(1, { name: null, system: "mac" }), one(2)] },
    [
      inAccount(1, {
        machine: one(1).machine,
        isLinkedToYou: true,
        since: secondsAt(2026, 11, 12, 9, 0),
      }),
      inAccount(2, { machine: one(2).machine, isLinkedToYou: true, since: today }),
      inAccount(3, { saysItIs: "mac", since: today }),
    ],
    now,
  );
  expect(spokes.map(({ name, under }) => [name, under])).toEqual([
    ["Um Mac", "entrou em 12 de dezembro"],
    ["Um 2", null],
    ["Um Mac", "entrou hoje, 14:20"],
  ]);
  expect(enteredAt(today, now)).toBe("entrou hoje, 14:20");
});

const noticed = (hasNotices: boolean) =>
  renderToStaticMarkup(
    <Hub
      here={{ name: "Windows", line: "você está aqui", drawn: "desk" }}
      spokes={spokesFor(2)}
      chosen={one(0).machine}
      hasNotices={hasNotices}
      onChoose={() => undefined}
      onJoin={() => undefined}
    />,
  );

test("with a notice the computers are also a list, which only a low window shows", async () => {
  expect(noticed(true).split("spoke in-row only-low").length).toBe(4);
  expect(noticed(false)).not.toContain("only-low");
  const css = await Bun.file(new URL("../style.css", import.meta.url)).text();
  expect(css).toMatch(/\.hub \.only-low \{\s*display: none;/);
  expect(css).toMatch(/\.hub\.has-notices > \.hub-scene \{\s*display: none;/);
});

test("the labels borrow no class from the rest of the app", async () => {
  const css = await Bun.file(new URL("../style.css", import.meta.url)).text();
  const page = renderToStaticMarkup(
    <Hub
      here={{ name: "Windows", line: "você está aqui", drawn: "desk" }}
      spokes={spokesFor(6)}
      chosen={HOME}
      onChoose={() => undefined}
      onJoin={() => undefined}
    />,
  );
  const used = new Set(
    [...page.matchAll(/class="(spoke[^"]*)"/g)].flatMap(([, all = ""]) => all.split(" ")),
  );
  expect(used.size).toBeGreaterThan(5);
  used.delete("secondary");
  for (const name of used) {
    const selectors = [...css.matchAll(/^([^{}@\n][^{}]*)\{/gm)].flatMap(([, all = ""]) =>
      all.split(",").map((part) => part.trim()),
    );
    const others = selectors.filter(
      (rule) => new RegExp(`\\.${name}(?![\\w-])`).test(rule) && !/\.(hub|spoke)/.test(rule),
    );
    expect({ name, others }).toEqual({ name, others: [] });
  }
});

const center = (spokes: readonly Spoke[], chosen: string) =>
  /<(button|p)[^>]*class="hub-here"[^>]*>/
    .exec(
      renderToStaticMarkup(
        <Hub
          here={{ name: "Windows", line: "você está aqui", drawn: "desk" }}
          spokes={spokes}
          chosen={chosen}
          onChoose={() => undefined}
          onJoin={() => undefined}
        />,
      ),
    )
    ?.at(0);

test("this computer is a button that brings its own card back, lit only while that card shows", () => {
  const far = spokesFor(2);
  expect(center(far, HOME)).toBe('<button type="button" class="hub-here" aria-pressed="true">');
  expect(center(far, one(0).machine)).toBe(
    '<button type="button" class="hub-here" aria-pressed="false">',
  );
  const withHome = spokesOf(home, { ...quiet, computers: [one(1)] });
  expect(center(withHome, HOME)).toContain('aria-pressed="false"');
  expect(center([], HOME)).toBe('<p class="hub-here">');
  const chosen: string[] = [];
  OwnButton({
    here: { name: "Windows", line: "você está aqui", drawn: "desk" },
    className: "hub-here",
    isHere: false,
    onChoose: (key) => chosen.push(key),
  }).props.onClick();
  expect(chosen).toEqual([HOME]);
});

const twin = one(1).machine;
const paired = (isWell: boolean) =>
  spokesOf(
    { ...home, isWell, isLinked: isWell },
    {
      ...quiet,
      computers: [one(1), one(2)],
      paths: { [twin]: { machine: twin, how: "internet", lastSeen: null } },
    },
  );

test("only a computer with a bridge, of the home system and not this one, can be the home one", () => {
  const all = [one(1, { system: "mac" }), one(2, { system: "mac", waiting: true }), one(4)];
  expect(twinOf(twin, null, all, "mac")).toBe(twin);
  expect(twinOf(twin, null, all, "windows")).toBeNull();
  expect(twinOf(twin, twin, all, "mac")).toBeNull();
  for (const at of [2, 3, 4]) expect(twinOf(one(at).machine, null, all, "mac")).toBeNull();
  expect(twinOf(null, null, all, "mac")).toBeNull();
});

test("with home answering there is one computer, and it opens the home bridge", () => {
  const all = paired(true);
  expect(opensInstead({ isWell: true, isLinked: true }, all[1])).toBe(false);
  expect(asOne(all, twin, false).map(({ key }) => key)).toEqual([HOME, one(2).machine]);
  expect(placeOf(twin, twin, false)).toBe(HOME);
});

test("away from home the same computer stays linked through the account", () => {
  const all = paired(false);
  expect(opensInstead({ isWell: false, isLinked: false }, all[1])).toBe(true);
  const shown = asOne(all, twin, true);
  expect(shown.map(({ key }) => key)).toEqual([twin, one(2).machine]);
  expect(shown[0]).toMatchObject({ line: "Ligado pela internet", isLinked: true });
  expect(placeOf(HOME, twin, true)).toBe(twin);
});

test("while home is still looked for, the account is shown at once", () => {
  expect(opensInstead(macState(null, 0), { isWell: true, isLinked: true })).toBe(true);
});

const withoutServer = (how: "none" | "direct") =>
  spokesOf(home, {
    ...quiet,
    computers: [one(1), one(2)],
    paths: {
      [twin]: { machine: twin, how, lastSeen: null },
      [one(2).machine]: { machine: one(2).machine, how: "direct", lastSeen: null },
    },
  });

test("a forgotten computer is no longer a place to send to or open in", () => {
  const store = new HostStore(demoDesk());
  const shown = () => spokesOf(home, store.read()).map(({ key }) => key);
  store.hear({ kind: "computers", all: [one(1), one(2)] });
  expect(shown()).toEqual([HOME, one(1).machine, one(2).machine]);
  store.hear({ kind: "computers", all: [one(1)] });
  expect(shown()).toEqual([HOME, one(1).machine]);
});

test("with the server down, home and who is on the same network still work", () => {
  for (const how of ["none", "direct"] as const) {
    const all = withoutServer(how);
    expect(opensInstead(home, all[1])).toBe(false);
    const shown = asOne(all, twin, false);
    expect(shown.map(({ key }) => key)).toEqual([HOME, one(2).machine]);
    expect(shown[0]).toMatchObject({ line: "1 agente", isLinked: true });
    expect(shown[1]).toMatchObject({ line: "Ligado direto", isLinked: true });
  }
});

test("when neither answers the home one stays", () => {
  const silent = { isWell: false, isLinked: false };
  expect(opensInstead(silent, silent)).toBe(false);
});

test("without knowing who is at home, both are shown", () => {
  expect(asOne(paired(true), null, false)).toHaveLength(3);
  expect(placeOf(one(2).machine, null, false)).toBe(one(2).machine);
});

const inTheAccountToo = (doing: Doing | null) =>
  renderToStaticMarkup(
    <AlsoInTheAccount name="Mac" home={null} onForget={() => {}} doing={doing} onShow={() => {}} />,
  );

test("what is still under way with the home computer can be opened again, and says what it is", () => {
  for (const [doing, line] of [
    ["waits", "Um pedido no Mac espera a sua resposta."],
    ["going", "Um pedido no Mac ainda está em andamento."],
    ["over", "Um pedido no Mac terminou. Veja o resultado."],
    ["draft", "Você começou uma mensagem para um agente do Mac."],
  ] as const) {
    expect(inTheAccountToo(doing)).toContain(line);
    expect(inTheAccountToo(doing)).toContain(">Ver</button>");
  }
  expect(inTheAccountToo(null)).toContain("também está na sua conta");
  expect(inTheAccountToo(null)).not.toContain("Ver</button>");
});

const linksDrawn = (spokes: Spoke[]) =>
  hubLayers("desk", spokes, 4, HOME, 0, true).flatMap(({ shapes }) =>
    shapes.flatMap((shape) =>
      shape.kind === "poly" && shape.dash?.[0] === 1 ? [[...shape.points]] : [],
    ),
  );
const inOne = (at: number) => inAccount(at, { machine: one(at).machine, isLinkedToYou: true });
const fiveOf = (links: [number, number][]) => {
  const machines = [inAccount(8, { isYou: true }), inOne(1), inOne(2), inOne(3), inAccount(4)];
  const computers = [one(1), one(2), one(3)];
  const spokes = spokesOf(null, { ...quiet, computers }, machines);
  return withTies(spokes, { machines, links }, null);
};

test("what is drawn between the others is what is written about them", () => {
  const spokes = fiveOf([
    [1, 2],
    [1, 4],
    [2, 4],
  ]);
  expect(spokes.map(({ tied }) => tied)).toEqual([
    "Ligado a Um 2 e um Windows",
    "Ligado a Um 1 e um Windows",
    null,
    "Ligado a Um 1 e Um 2",
  ]);
  expect(spokes[3]).toMatchObject({ line: "Ligado a Um 1 e Um 2", opens: "join" });
  const ends = spokes.reduce((all, { tiedTo }) => all + (tiedTo?.length ?? 0), 0);
  expect(linksDrawn(spokes)).toHaveLength(ends / 2);
  const shown = renderToStaticMarkup(
    <Hub
      here={{ name: "Windows", line: "você está aqui", drawn: "desk" }}
      spokes={spokes}
      chosen={HOME}
      onChoose={() => undefined}
      onJoin={() => undefined}
    />,
  );
  expect(shown.match(/Ligado a [^<]+/g)).toHaveLength(3);
});

test("a link between the others never makes a bridge of ours, nor one of theirs to somebody unseen", () => {
  const without = fiveOf([]);
  const spokes = fiveOf([
    [4, 8],
    [1, 9],
    [3, 3],
  ]);
  expect(spokes).toEqual(without);
  expect(spokes[3]).toMatchObject({ line: "Sem ponte", isLinked: false, opens: "join" });
  const linked = fiveOf([[1, 4]]);
  expect(linked[3]).toMatchObject({ isLinked: false, opens: "join" });
  expect(bridgesDrawn(linked)).toEqual(bridgesDrawn(without));
});

test("a link of the others goes around this computer, never through it", () => {
  const all = fiveOf([
    [1, 2],
    [1, 3],
    [1, 4],
    [2, 3],
    [2, 4],
    [3, 4],
  ]);
  const drawn = linksDrawn(all);
  expect(drawn).toHaveLength(6);
  for (const points of drawn)
    for (let at = 0; at < points.length; at += 2) {
      const [x, y] = [(points[at] ?? 0) - 590, (points[at + 1] ?? 0) - 178];
      expect(Math.hypot(x / 78, y / 44)).toBeGreaterThan(1);
    }
});

test("without what the server says there are no links, and many names are counted", () => {
  const spokes = fiveOf([]);
  expect(withTies(spokes, null, null).every(({ tied }) => tied === null)).toBe(true);
  const machines = [1, 2, 3, 4, 5].map(inOne);
  const computers = [1, 2, 3, 4, 5].map((at) => one(at));
  const links = [2, 3, 4, 5].map((to): [number, number] => [1, to]);
  const many = withTies(spokesOf(null, { ...quiet, computers }), { machines, links }, null);
  expect(many[0]?.tied).toBe("Ligado a Um 2, Um 3 e mais 2");
});

test("the computer at home is one in the links too", () => {
  const same = one(7).machine;
  const computers = [one(7), one(2)];
  const machines = [inOne(7), inOne(2)];
  const all = asOne(spokesOf(home, { ...quiet, computers }, machines), same, false);
  const tied = withTies(all, { machines, links: [[2, 7]] }, same);
  expect(tied.map(({ key, tiedTo }) => [key, tiedTo])).toEqual([
    [HOME, [one(2).machine]],
    [one(2).machine, [HOME]],
  ]);
});

test("both apps write the links with the same words", () => {
  for (const { names, says } of tiedLines) expect(tiedLine(names)).toBe(says);
});

test("a name told by another computer is only a label of one with no bridge here", () => {
  const machines = [inOne(1), inAccount(4)];
  const told = { 1: "Falso", 4: "Port\u200b\u00e1til" };
  const spokes = spokesOf(null, { ...quiet, computers: [one(1)] }, machines, undefined, told);
  expect(spokes.map(({ name, opens }) => [name, opens])).toEqual([
    ["Um 1", "panel"],
    ["Portátil", "join"],
  ]);
  const empty = spokesOf(null, { ...quiet, computers: [] }, [inAccount(4)], undefined, { 4: " " });
  expect(empty[0]?.name).toBe("Um Windows");
});
