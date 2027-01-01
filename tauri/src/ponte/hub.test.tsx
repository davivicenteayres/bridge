import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AccountMachine } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { demoList } from "../host/desk.ts";
import { unlinked as unlinkedMac } from "../mac/macView.ts";
import { ponteHeading } from "../tabs/ponteHeading.ts";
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
  spokesOf,
  type Home,
  type Spoke,
} from "./hub.ts";
import { demoDesk } from "../host/desk.ts";
import { HostStore, type Doing } from "../host/store.ts";
import { AlsoInTheAccount } from "./Forget.tsx";
import { Hub } from "./Hub.tsx";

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
  expect(noticed(true).split("spoke in-row only-low").length).toBe(3);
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
