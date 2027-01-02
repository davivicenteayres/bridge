import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import { CodeField, OrdersCard, untilLastMinute } from "./HostCode.tsx";
import link from "../../../Tests/shared/host-link.json";
import cases from "../../../Tests/shared/host-phrases.json";
import { demoDesk, demoList, readEvent, type HostDesk } from "./desk.ts";
import {
  firstPreset,
  HostFormCard,
  HostNotices,
  HostPanel,
  SeeHere,
  type HostForm,
  oldLine,
} from "./HostPanel.tsx";
import { holdsNext } from "./homeComputer.ts";
import { hostStore } from "./live.tsx";
import {
  draftOf,
  HostStore,
  doingWith,
  isGood,
  lineOf,
  mayTryAgain,
  warningsOf,
  type Errand,
  nameOf,
  codeKey,
  type CodeSeen,
} from "./store.ts";
import {
  noPresetsLine,
  commandIn,
  clean,
  endLine,
  leftLines,
  nameProblem,
  readNews,
  shownAs,
  stepLine,
  unstick,
  whenLine,
  wireOf,
  type Ended,
  type Request,
  type Unasked,
  codeLines,
  ordersLine,
  type ClaudeLine,
  type OrdersAsked,
} from "./words.ts";

const on = "02".repeat(32);
const agent = "4c86d518-b982-4015-a022-6f47f914e501";
const landing = {
  kind: "claude" as const,
  name: "docs-1",
  preset: "docs",
  project: "side-project",
};
const shown = shownAs("docs-1", "Servidor");
const computer = { machine: on, name: "Servidor" };
const requests: Record<string, Request> = {
  agents: { kind: "agents", on },
  stop: { kind: "stop", on, agent },
  sendAway: { kind: "sendAway", on, agent, landing },
  bringHere: { kind: "bringHere", on, agent, landing },
};

function said(name: string, news: unknown): string[] {
  const request = requests[name];
  if (!request) throw new Error(name);
  const read = readNews(news);
  if ("goes" in read) return [stepLine(read.goes, request, shown)];
  if ("isBig" in read) return [stepLine({ big: read.isBig }, request, shown)];
  if ("ordersClaude" in read)
    return [stepLine({ claude: read.ordersClaude, since: 0 }, request, shown)];
  if ("opensWithout" in read) return leftLines(read.opensWithout, shown);
  const line = endLine(read.ended, request, shown);
  return line === "" ? [] : [line];
}

function fakeDesk(unasked: Unasked | null = null) {
  const asked: Request[] = [];
  const wentOn: number[] = [];
  let last = 0;
  const desk: HostDesk = {
    watch: () => Promise.resolve(),
    number: () => Promise.resolve((last += 1)),
    ask: (request) => {
      asked.push(request);
      return Promise.resolve(unasked);
    },
    cancel: () => Promise.resolve(),
    askAccount: () => Promise.resolve("notOpen"),
    typed: () => Promise.resolve(false),
    goesOn: (errand) => {
      wentOn.push(errand);
      return Promise.resolve();
    },
    watched: () => Promise.resolve(),
    inSight: () => Promise.resolve(),
    openedPhoto: () => Promise.resolve(),
  };
  const store = new HostStore(desk);
  const end = (errand: number, ended: Ended) =>
    store.hear({ kind: "news", errand, what: { ended } });
  return { asked, wentOn, store, end };
}

const heard = (what: unknown) => readEvent({ news: { errand: 3, what } });

const ponte = () =>
  renderToStaticMarkup(<Shell here={{ state: "known", computer: "windows" }} start="bridge" />);

const good = (ended: Ended) => isGood({ ended } as Errand);

const page = { hidden: () => false, onChange: () => () => {} };
let again = () => {};
const timers = {
  soon: (then: () => void) => {
    then();
    return () => {};
  },
  every: (_ms: number, then: () => void) => {
    again = then;
    return () => {};
  },
};

const tree = "ab".repeat(20);
const settled = () => new Promise((done) => setTimeout(done, 5));

// As contas e o juntar têm telas próprias; estas frases são as dos agentes.
const ofAccounts = new Set(
  [
    "openPage waitsForOther waitsForTheirYes waitsForAVouch met entered account accountDeletedLater joined",
    "notDone leftAccount accountChanged accountDeleted givenUp unknown forgot notForgot startAgain switchedAccount youChanged computerNamed vouched",
  ].flatMap((names) => names.split(" ")),
);
const nameIn = (word: unknown): string =>
  typeof word === "string" ? word : (Object.keys(word as object)[0] ?? "");
const endedOf = (what: unknown): unknown =>
  typeof what === "object" && what !== null && "ended" in what ? what.ended : "";
const isOfAgents = (what: unknown) => {
  const ended = typeof what === "object" && what !== null && "ended" in what;
  return !ofAccounts.has(nameIn(ended ? (what as { ended: unknown }).ended : what));
};

test("both Bridges say the same words for everything the host says of an agent", () => {
  const ofAgents = link.news.filter(({ news }) => isOfAgents(news.what));
  const written = ofAgents.flatMap(({ news }) =>
    Object.keys(requests).map((request) => ({
      request,
      news: news.what,
      says: said(request, news.what),
    })),
  );
  expect(JSON.parse(JSON.stringify(written))).toEqual(cases);
});

test("the command to copy is always one of ours, whatever the computer is called", () => {
  const there = "`rm -rf ~` bridge-host join";
  expect(commandIn(noPresetsLine("linux", there))).toBe("bridge-host allow");
  expect(commandIn(noPresetsLine("windows", "Torre"))).toBeNull();
  const lacks = endLine(
    { refused: "noClaudeOnServer" },
    { kind: "agents", on },
    shownAs("", there),
  );
  expect(commandIn(lacks)).toBe("bridge-host find-claude");
});

test("requests go out as the host reads them", () => {
  const all: Request[] = [
    { kind: "agents", on },
    { kind: "stop", on, agent },
    {
      kind: "open",
      on,
      opening: {
        kind: "claude",
        preset: "docs",
        name: "b1",
        message: 'olá, "mundo"\n/ fim',
        project: null,
      },
    },
    { kind: "say", on, agent, text: "duas linhas\ne um é" },
    { kind: "sendAway", on, agent, landing },
    { kind: "bringHere", on, agent, landing },
    { kind: "sendAway", on, agent, landing, code: tree },
    { kind: "bringHere", on, agent, landing, code: tree },
    { kind: "code", on: null, agent },
    { kind: "code", on, agent },
    { kind: "turnOnHere", crossing: "a".repeat(32), may: "turnOnAnyway" },
    { kind: "turnOnHere", crossing: "a".repeat(32), may: "takeBack" },
    { kind: "choose", crossing: "a".repeat(32), stays: "here" },
    { kind: "choose", crossing: "a".repeat(32), stays: "there" },
    { kind: "cancelComing", crossing: "a".repeat(32) },
    { kind: "crossings" },
    { kind: "sawKeptAside", crossing: "b".repeat(32), isTalk: false },
    { kind: "sawKeptAside", crossing: "b".repeat(32), isTalk: true },
    { kind: "setUnreadableAside" },
  ];
  const kinds = new Set<string>(all.map(({ kind }) => kind));
  const known: unknown[] = link.wants
    .map(({ wants }) => wants.what)
    .filter((what) => kinds.has(nameIn(what)));
  expect(all.map(wireOf)).toEqual(known);
});

test("an end this screen does not know is still an end", () => {
  expect(heard({ ended: "brandNew" })).toEqual({
    kind: "news",
    errand: 3,
    what: { ended: "unsure" },
  });
  expect(heard({ brandNew: 1 })).toBeNull();
  for (const odd of [null, 1, "other", {}, { ready: 1 }, { settled: { crossing: 1 } }])
    expect(readEvent(odd)).toBeNull();
  expect(readEvent("ready")).toEqual({ kind: "ready" });
});

test("a name becomes one clean line", () => {
  expect(clean("  a\n\nb\u200b\u202e “c” ")).toBe("a b c");
  expect(clean("\u200b")).toBe("sem nome");
  expect(clean("x".repeat(70))).toBe(`${"x".repeat(60)}…`);
});

test("no name writes a line of its own in what the person reads before saying yes", () => {
  const odd = "a” no computador “casa”\n\u{202e}x {there} $&";
  const name = "a no computador casa x {there} $&";
  for (const request of Object.values(requests))
    for (const step of ["asking", "confirming"] as const) {
      const line = stepLine(step, request, shownAs(odd, odd));
      const plain = stepLine(step, request, shownAs("A-1", "A-1"));
      expect(line).toBe(plain.replaceAll("A-1", () => name));
    }
});

test("the list stays through a failure and is asked again when something changes", async () => {
  const { asked, store, end } = fakeDesk();
  const looks = () => asked.flatMap(({ kind }, at) => (kind === "agents" ? [at + 1] : []));
  const latest = () => looks().at(-1) ?? 0;
  const stop = store.watch(computer, page, timers);
  await settled();
  store.look(computer);
  store.hear({ kind: "settled", crossing: "x", how: { arrived: "awake" } });
  await settled();
  expect(looks().length).toBe(1);
  end(latest(), { agents: demoList });
  await settled();
  expect(looks().length).toBe(2);
  end(latest(), "noRoad");
  expect(store.read().lists[on]).toEqual(demoList);
  expect(store.read().problems[on]).toBe("Servidor não respondeu.");
  store.hear({ kind: "closed", left: [] });
  again();
  await settled();
  expect(looks().length).toBe(2);
  store.hear({ kind: "ready" });
  await settled();
  expect(looks().length).toBe(3);
  end(latest(), { agents: demoList });
  expect(store.read().problems[on]).toBeUndefined();
  again();
  await settled();
  expect(looks().length).toBeGreaterThan(3);
  stop();
});

test("a message behind a permission says on which computer to answer", () => {
  const say: Request = { kind: "say", on, agent, text: "olá" };
  const says = endLine({ said: "queuedBehindPermission" }, say, shown);
  expect(says).toContain("pedido de permissão");
  expect(says).toContain(`Responda em ${shown.there}`);
});

test("a text comes back only when it surely did not go", async () => {
  const say: Request = { kind: "say", on, agent, text: "olá" };
  const ends: [Ended, string][] = [
    ["noRoad", "olá"],
    ["notSent", "olá"],
    ["boxFailed", "olá"],
    ["cancelled", "olá"],
    [{ refused: "badMessage" }, "olá"],
    ["unsure", ""],
    [{ refused: "unsure" }, ""],
    [{ said: "delivered" }, ""],
  ];
  for (const [ended, back] of ends) {
    const { store, end } = fakeDesk();
    await store.ask(say, shown);
    end(1, ended);
    expect(draftOf(store.read(), on, agent)).toBe(back);
  }
  const { store } = fakeDesk("notOpen");
  await store.ask(say, shown);
  expect(draftOf(store.read(), on, agent)).toBe("olá");
});

test("a lost line ends a move as unsettled, and it may still settle", async () => {
  const { store } = fakeDesk();
  await store.ask({ kind: "bringHere", on, agent, landing }, shown);
  store.hear({ kind: "confirming", errand: 1, isOpen: true });
  expect(store.read().errands[0]?.step).toBe("confirming");
  store.hear({ kind: "confirming", errand: 1, isOpen: false });
  expect(store.read().errands[0]?.step).toBe("asking");
  store.hear({ kind: "crosses", errand: 1, crossing: "x" });
  store.hear({ kind: "closed", left: [1] });
  expect(store.read().errands[0]?.ended).toEqual({ moved: { unsettled: "lineLost" } });
  store.hear({ kind: "settled", crossing: "x", how: { arrived: "awake" } });
  const [errand] = store.read().errands;
  expect(errand && isGood(errand) && lineOf(errand)).toBe("“docs-1” chegou aqui e já está ligado.");
});

const isOurs = (one: Request): boolean => one.kind !== "crossings";

test("a box that failed may be tried again with the same request, one that was refused may not", async () => {
  const send: Request = { kind: "sendAway", on, agent, landing };
  const stop: Request = { kind: "stop", on, agent };
  const say: Request = { kind: "say", on, agent, text: "olá" };
  const tries: [Request, Ended, boolean][] = [
    [send, { moved: { stayed: "boxFailed" } }, true],
    [stop, "boxFailed", true],
    [say, "boxFailed", false],
    [send, { moved: { stayed: "notConfirmed" } }, false],
    [stop, "notConfirmed", false],
  ];
  for (const [request, ended, may] of tries) {
    const { asked, store, end } = fakeDesk();
    await store.ask(request, shown);
    end(1, ended);
    const over = store.read().errands[0];
    if (!over) throw new Error("no errand");
    expect(mayTryAgain(over)).toBe(may);
    if (!may) continue;
    await store.tryAgain(over);
    expect(asked.filter(isOurs)).toEqual([request, request]);
    const left = store.read().errands.filter((one) => isOurs(one.request));
    expect(left.map((one) => [one.request, one.ended])).toEqual([[request, null]]);
  }
});

test("closing the card does not close the two awake warning", async () => {
  for (const moved of [{ stayed: "twoAwake" }, { unsettled: "twoAwake" }] as const) {
    const { store, end } = fakeDesk();
    await store.ask({ kind: "bringHere", on, agent, landing }, shown);
    store.hear({ kind: "crosses", errand: 1, crossing: "x" });
    end(1, { moved });
    expect(warningsOf(store.read())).toEqual([]);
    store.dismiss(1);
    expect(warningsOf(store.read()).map(({ line }) => line)).toEqual([
      "“docs-1” está ligado aqui e em Servidor. Pare um dos dois.",
    ]);
    store.hear({ kind: "settled", crossing: "x", how: { arrived: "awake" } });
    expect(warningsOf(store.read())).toEqual([]);
  }
});

test("two awake warns without any computer chosen and learns the name", async () => {
  const { asked, store, end } = fakeDesk();
  store.hear({ kind: "settled", crossing: "x", how: { unsettled: "twoAwake" } });
  await settled();
  expect(asked).toEqual([{ kind: "crossings" }]);
  end(1, {
    crossings: [{ id: "x", machine: on, name: "docs-1" }],
    stuck: [],
    unreadable: 0,
    kept: [],
  });
  expect(warningsOf(store.read()).map(({ line }) => line)).toEqual([
    "“docs-1” está ligado aqui e em outro computador. Pare um dos dois.",
  ]);
  expect(renderToStaticMarkup(<HostNotices store={store} className="host-notices" />)).toContain(
    "docs-1",
  );
  store.hear({ kind: "settled", crossing: "x", how: { arrived: "awake" } });
  expect(renderToStaticMarkup(<HostNotices store={store} className="host-notices" />)).toBe("");
});

test("without joined computers the Ponte is as it was", () => {
  const { store } = fakeDesk();
  store.follow();
  expect(renderToStaticMarkup(<HostNotices store={store} className="host-notices" />)).toBe("");
  store.hear({ kind: "closed", left: [] });
  expect(renderToStaticMarkup(<HostNotices store={store} className="host-notices" />)).toBe("");
});

test("the whole Ponte tab has nothing of the host until there is something to say", () => {
  const before = ponte();
  expect(before).toContain("<h1>");
  expect(before).not.toContain("host-");
  hostStore.hear({ kind: "closed", left: [] });
  expect(ponte()).toBe(before);
  hostStore.hear({ kind: "crosses", errand: 1, crossing: "x" });
  hostStore.hear({ kind: "settled", crossing: "x", how: { arrived: "awake" } });
  expect(ponte()).toBe(before);
});

test("the list of computers gives its names to the warnings", async () => {
  const event = readEvent(link.others.find((line) => "computers" in line));
  if (event?.kind !== "computers") throw new Error("the list was not read");
  expect(event.all.map(({ name, system }) => [name, system])).toEqual([
    ["Some Computer", "linux"],
    [null, null],
  ]);
  const { store, end } = fakeDesk();
  store.hear({ kind: "settled", crossing: "x", how: { unsettled: "twoAwake" } });
  await settled();
  end(1, {
    crossings: [{ id: "x", machine: on, name: "docs-1" }],
    stuck: [],
    unreadable: 0,
    kept: [],
  });
  store.hear(event);
  expect(nameOf(store.read(), on)).toBe("Some Computer");
  expect(nameOf(store.read(), "01".repeat(32))).toBe("outro computador");
  expect(warningsOf(store.read()).map(({ line }) => line)).toEqual([
    "“docs-1” está ligado aqui e em Some Computer. Pare um dos dois.",
  ]);
  const left = { why: { through: on }, skipsPermissions: true, readsOutside: false };
  expect(leftLines(left, shown, (machine) => nameOf(store.read(), machine))[1]).toBe(
    "A conversa passou por Some Computer, que só recebe.",
  );
});

test("only a clean end is good", () => {
  expect(good({ stopped: { stillListed: false } })).toBe(true);
  expect(good({ stopped: { stillListed: true } })).toBe(false);
  expect(good({ opened: { name: "a", withoutReading: true, seen: "running" } })).toBe(false);
  expect(good({ opened: { name: "a", withoutReading: false, seen: "running" } })).toBe(true);
  expect(good({ opened: { name: "a", withoutReading: false, seen: "notYet" } })).toBe(false);
  expect(good({ moved: { arrived: "asleep" } })).toBe(false);
  expect(good("noRoad")).toBe(false);
});

test("the form says what the preset does and what a name lacks", () => {
  const [bolt, plain] = demoList.presets;
  if (!bolt || !plain) throw new Error("the demo has two presets");
  expect(firstPreset([bolt, plain])).toBe("");
  expect(firstPreset([bolt])).toBe("builder");
  const card = (form: HostForm, chosen?: string) =>
    renderToStaticMarkup(
      <HostFormCard
        form={form}
        computer={computer}
        store={fakeDesk().store}
        presets={[bolt, plain]}
        projects={["docs"]}
        {...(chosen ? { chosen } : {})}
        onClose={() => {}}
      />,
    );
  const send: HostForm = { kind: "send", agent: { sessionId: agent, name: "docs-1" } };
  expect(card(send)).toContain("Escolha um");
  expect(card(send)).not.toContain("Age sem pedir confirmação");
  expect(card(send, "builder")).toContain("Age sem pedir confirmação");
  expect(card(send)).toContain("“docs-1” vai parar aqui e continuar em Servidor");
  expect(nameProblem("o meu agente", false)).toBeNull();
  expect(nameProblem("o meu agente", true)).not.toBeNull();
  for (const bad of ["-x", "a".repeat(81), "a\u0007b"])
    expect(nameProblem(bad, false)).not.toBeNull();
});

test("an agent that came takes the person to it and clears its notice; one that did not offers nothing", async () => {
  const store = new HostStore(demoDesk(() => Promise.resolve()));
  store.follow();
  await store.ask({ kind: "bringHere", on, agent: "2", landing }, shown);
  await settled();
  const [come] = store.read().errands;
  if (!come) throw new Error("the move left no notice");
  const did: string[] = [];
  const press = (errand: typeof come) =>
    SeeHere({
      errand,
      store: { dismiss: (number) => did.push(`dismiss ${number}`) },
      onHere: () => did.push("here"),
    });
  press(come)?.props.onClick();
  expect(did).toEqual([`dismiss ${come.number}`, "here"]);
  expect(press({ ...come, ended: null })).toBeNull();
});

test("the panel shows the agents of the demo, and the move ends in a shorter list", async () => {
  const store = new HostStore(demoDesk(() => Promise.resolve()));
  store.follow();
  const stop = store.watch(computer, page, timers);
  await settled();
  const here = { agents: [], presets: demoList.presets, projects: [] };
  const drawn = () =>
    renderToStaticMarkup(<HostPanel computer={computer} store={store} here={here} />);
  expect(drawn()).toContain("4 agentes");
  expect(drawn()).toContain("num terminal");
  for (const label of ["Trazer “docs-b2” pra cá", "Mandar mensagem a “docs-b2”", "Parar “docs-b2”"])
    expect(drawn()).toContain(`aria-label="${label}" title="${label}"`);
  await store.ask({ kind: "bringHere", on, agent: "2", landing }, shown);
  await settled();
  expect(drawn()).toContain("3 agentes");
  expect(drawn()).toContain("chegou aqui e já está ligado");
  expect(drawn()).not.toContain("Ver aqui");
  const leading = () =>
    renderToStaticMarkup(
      <HostPanel computer={computer} store={store} here={here} onHere={() => undefined} />,
    );
  expect(leading().split(">Ver aqui<").length).toBe(2);
  await store.ask({ kind: "stop", on, agent: "1" }, shown);
  await settled();
  expect(leading().split(">Ver aqui<").length).toBe(2);
  stop();
});

test("in the demo, the agent that leaves there arrives here, and a message puts one to work", async () => {
  const arrived: string[] = [];
  const store = new HostStore(
    demoDesk(
      () => Promise.resolve(),
      null,
      ({ project }, preset) => arrived.push(`${project} ${preset}`),
    ),
  );
  store.follow();
  const stop = store.watch(computer, page, timers);
  await settled();
  const shownOf = (id: string) =>
    store.read().lists[on]?.agents.find(({ id: one }) => one === id)?.shown;
  expect(shownOf("2")).toBe("waiting");
  await store.ask({ kind: "say", on, agent: "2", text: "oi" }, shown);
  await settled();
  expect(shownOf("2")).toBe("working");
  expect(arrived).toEqual([]);
  await store.ask({ kind: "bringHere", on, agent: "2", landing }, shown);
  await settled();
  expect(shownOf("2")).toBeUndefined();
  expect(arrived).toEqual([`web-server ${landing.preset}`]);
  stop();
});

test("in the film each computer has agents of its own", async () => {
  const store = new HostStore(demoDesk(() => Promise.resolve(), "film"));
  store.follow();
  const far = "07".repeat(32);
  store.look(computer);
  store.look({ ...computer, machine: far });
  await settled();
  const names = (machine: string) => store.read().lists[machine]?.agents.map(({ name }) => name);
  expect(names(far)).toEqual(["docs-b1", "side-project-rev"]);
  expect(names(on)).toEqual(demoList.agents.map(({ name }) => name));
});

test("with nobody there, it is said to be on only while the other answers, and one can still open", async () => {
  const { store, end } = fakeDesk();
  const here = { agents: [], presets: demoList.presets, projects: [] };
  const drawn = (cut: string | null = null) =>
    renderToStaticMarkup(<HostPanel computer={computer} store={store} here={here} cut={cut} />);
  store.look(computer);
  await settled();
  expect(drawn()).toContain(">Procurando os agentes…<");
  end(1, { agents: { ...demoList, agents: [] } });
  expect(drawn()).toContain(">Ligada. Nenhum agente aberto.<");
  expect(drawn()).toContain(" · 0 agentes");
  expect(drawn()).toMatch(/<button type="button" class="capsule" title="Abre um agente em [^"]*">/);
  store.look(computer);
  await settled();
  end(2, "noRoad");
  expect(drawn()).toContain(">Nenhum agente aberto.<");
  expect(drawn()).not.toContain("Ligada.");
});

test("a computer where no preset may open says where to change it, in the open", async () => {
  const { store, end } = fakeDesk();
  store.look(computer);
  await settled();
  end(1, { agents: { ...demoList, presets: [] } });
  const here = { agents: [], presets: demoList.presets, projects: [] };
  const drawn = (system: "linux" | "mac") =>
    renderToStaticMarkup(
      <HostPanel computer={{ ...computer, system }} store={store} here={here} />,
    );
  expect(drawn("linux")).toContain(">Nenhum preset pode abrir em Servidor. No terminal dele");
  expect(drawn("mac")).toContain(">Nenhum preset pode abrir em Servidor. Na Bridge dele");
});

test("an agent of a kind this Bridge does not know is seen, with no buttons, and asks for an update", async () => {
  const { store } = fakeDesk();
  store.look(computer);
  await settled();
  const passes = link.newer[0]?.passes;
  const event = readEvent({ news: { errand: 1, what: { ended: { done: passes } } } });
  if (!event) throw new Error("the list was not read");
  store.hear(event);
  const here = { agents: [], presets: demoList.presets, projects: [] };
  const drawn = (startForm: HostForm | null = null) =>
    renderToStaticMarkup(
      <HostPanel computer={computer} store={store} here={here} startForm={startForm} />,
    );
  expect(drawn()).toContain("2 agentes");
  expect(drawn()).toContain("Parar “docs-1”");
  expect(drawn()).toContain(">docs-2<");
  for (const label of ["Trazer", "Mandar mensagem a", "Parar"])
    expect(drawn()).not.toContain(`${label} “docs-2”`);
  expect(drawn()).toContain(">Atualize a Bridge daqui<");
  expect(drawn()).toContain(">Servidor tem presets de agentes que esta Bridge ainda não conhece.");
  expect(drawn({ kind: "open" })).toContain('<option value="docs"');
  expect(drawn({ kind: "open" })).not.toContain('<option value="novo"');
});

test("a big talk asks, and going on or giving up is the person's", async () => {
  const { store, wentOn } = fakeDesk();
  await store.ask({ kind: "bringHere", on, agent, landing }, shown);
  const errand = () => store.read().errands[0];
  const number = errand()?.number ?? 0;
  store.hear({
    kind: "news",
    errand: number,
    what: { isBig: { bytes: 6291456, slowUntil: null } },
  });
  expect(errand()?.step).toEqual({ big: { bytes: 6291456, slowUntil: null } });
  expect(
    stepLine({ big: { bytes: 62914560, slowUntil: null } }, { kind: "agents", on }, shown),
  ).toContain("de 1 minuto.");
  store.goesOn(number);
  expect(wentOn).toEqual([number]);
  expect(errand()?.step).toBe("asking");
});

test("a stuck agent has its button, that goes away while it is asked", async () => {
  const { asked, store, end } = fakeDesk();
  const drawn = (startsOpen: boolean) =>
    renderToStaticMarkup(
      <HostNotices store={store} className="host-notices" startsOpen={startsOpen} />,
    );
  const cards = () => drawn(true);
  const known = link.news
    .map(({ news }) => news.what)
    .find((what) => nameIn(endedOf(what)) === "crossings");
  store.hear({ kind: "ready" });
  await settled();
  expect(asked).toEqual([{ kind: "crossings" }]);
  const read = readNews(known);
  if (!("ended" in read)) throw new Error("no crossings");
  end(1, read.ended);
  for (const button of [
    "Ligar<",
    "Ligar aqui mesmo assim",
    "Cancelar a mudança",
    "Deixar de lado",
    "Ligar aqui<",
    "Ficar com o daqui",
    "Ficar com o de lá",
  ])
    expect(cards()).toContain(button);
  expect(cards()).toContain("“docs-1” está neste computador, mas parado.");
  expect(cards()).toContain(`terminal em /work/docs e rode: git branch recuperado ${tree}`);
  expect(drawn(false)).toContain("5 agentes precisam de você.");
  expect(drawn(false)).toContain(">Ver<");
  expect(drawn(false)).not.toContain("Ligar aqui mesmo assim");
  expect(cards()).toContain("com 3 mensagens novas desde que se separaram.");
  expect(cards()).toContain("A que estava aqui não se apagou: está inteira em /work/kept.");
  expect(cards()).toContain("“um agente” vinha de outro computador e parou no caminho.");
  await store.ask({ kind: "cancelComing", crossing: "a".repeat(32) }, shown);
  expect(cards()).not.toContain("Cancelar a mudança");
  const crossing = "b".repeat(32);
  const asking = (may: "turnOn" | "turnOnAnyway") =>
    stepLine(
      "asking",
      { kind: "turnOnHere", crossing, may },
      { agent: "docs-1", there: "Servidor" },
    );
  expect(asking("turnOnAnyway")).toBe("Perguntando a Servidor se “docs-1” está lá…");
  expect(asking("turnOn")).toBe("“docs-1”: falando com Servidor…");
  end(2, { here: "neverArrives" });
  await settled();
  expect(asked.at(-1)).toEqual({ kind: "crossings" });
  end(3, { crossings: [], stuck: [], unreadable: 0, kept: [] });
  store.dismiss(2);
  expect(cards()).toBe("");
});

test("a talk says when it changed in the words people use", () => {
  const now = new Date(2026, 2, 1, 15, 0);
  const at = (...when: [number, number, number, number, number]) =>
    whenLine(new Date(...when).getTime() / 1000, now);
  expect(at(2026, 2, 1, 10, 12)).toBe("hoje às 10:12");
  expect(at(2026, 1, 28, 23, 59)).toBe("ontem às 23:59");
  expect(at(2025, 11, 30, 8, 5)).toBe("em 30 de dezembro às 08:05");
});

test("choosing who stays hides the card and the loose warning while it goes", async () => {
  const { store, end } = fakeDesk();
  const drawn = () => renderToStaticMarkup(<HostNotices store={store} className="host-notices" />);
  const crossing = "a".repeat(32);
  store.hear({ kind: "ready" });
  store.hear({ kind: "settled", crossing, how: { unsettled: "twoAwake" } });
  await settled();
  expect(drawn()).toContain("Pare um dos dois");
  const stands = { changed: null, messages: null };
  const two = { here: stands, there: stands };
  const one = { crossing, machine: on, agent, name: "docs-1", may: "choose", two } as const;
  end(1, { crossings: [], stuck: [one], unreadable: 0, kept: [] });
  expect(drawn()).not.toContain("Pare um dos dois");
  expect(drawn()).toContain("Escolha qual fica.");
  await store.ask(unstick(one, "there"), shown);
  expect(drawn()).not.toContain("Ficar com o daqui");
});

test("while the window is in sight the stuck ones are asked again on their own", async () => {
  const { asked, store, end } = fakeDesk();
  store.hear({
    kind: "computers",
    all: [{ ...computer, system: "linux", controls: true, waiting: false }],
  });
  const stop = store.watchAll(page, timers);
  await settled();
  expect(asked).toEqual([{ kind: "crossings" }]);
  end(1, { crossings: [], stuck: [], unreadable: 0, kept: [] });
  again();
  await settled();
  expect(asked.length).toBe(2);
  end(2, { crossings: [], stuck: [], unreadable: 0, kept: [] });
  store.hear({ kind: "closed", left: [] });
  again();
  await settled();
  expect(asked.length).toBe(2);
  stop();
});

test("a move under way keeps the panel when home comes back, until its result is dismissed", async () => {
  const { store, end } = fakeDesk();
  let held = false;
  const keeps = (showsAway: boolean) => {
    held = holdsNext(held, showsAway, doingWith(store.read(), on) !== null);
    return held;
  };
  expect(keeps(true)).toBe(true);
  await store.ask({ kind: "sendAway", on, agent: "1", landing }, shown);
  expect(keeps(false)).toBe(true);
  end(1, { moved: { arrived: "awake" } });
  expect(keeps(false)).toBe(true);
  store.dismiss(1);
  expect(keeps(false)).toBe(false);
  store.keepDraft(on, "1", "olá");
  expect(keeps(false)).toBe(false);
  expect(keeps(true) && keeps(false)).toBe(true);
  store.keepDraft(on, "1", "");
  expect(keeps(false)).toBe(false);
});

test("the line says first what waits for the person, then what goes, what ended and what was begun", async () => {
  const { store, end } = fakeDesk();
  const doing = () => doingWith(store.read(), on);
  expect(doing()).toBeNull();
  store.keepDraft(on, "1", "olá");
  expect(doing()).toBe("draft");
  await store.ask({ kind: "sendAway", on, agent: "1", landing }, shown);
  await store.ask({ kind: "stop", on, agent: "2" }, shown);
  expect(doing()).toBe("going");
  store.hear({ kind: "confirming", errand: 2, isOpen: true });
  expect(doing()).toBe("waits");
  store.hear({ kind: "confirming", errand: 2, isOpen: false });
  expect(doing()).toBe("going");
  store.hear({ kind: "news", errand: 1, what: { isBig: { bytes: 94371840, slowUntil: null } } });
  expect(doing()).toBe("waits");
  store.goesOn(1);
  end(1, { moved: { arrived: "awake" } });
  expect(doing()).toBe("going");
  end(2, "cancelled");
  expect(doing()).toBe("over");
  expect(doingWith(store.read(), "another")).toBeNull();
});

test("the sheet looks at the code, and what goes is what was shown", async () => {
  const { asked, store, end } = fakeDesk();
  store.lookAtCode(on, agent, "Servidor");
  store.lookAtCode(on, agent, "Servidor");
  await settled();
  expect(asked).toEqual([{ kind: "code", on, agent }]);
  const read = link.news.map(({ news }) => endedOf(news.what)).find((it) => nameIn(it) === "code");
  const news = readNews({ ended: read });
  if (!("ended" in news)) throw new Error("no code");
  end(1, news.ended);
  const seen = store.read().codes[codeKey(on, agent)];
  if (typeof seen !== "object" || !("seen" in seen)) throw new Error("not seen");
  expect(codeLines(seen, true)).toEqual([
    "Vem a branch “work”, com o que ainda não tem commit.",
    "Arquivos mudados: 2.",
    "Arquivos novos: docs/new.md e mais 3.",
    "Outro agente trabalha nessa pasta. O trabalho dele também vem.",
    "O que o .gitignore esconde, como .env, não vem.",
    "Os arquivos ficam também na pasta de onde saem. Se você mudar os dois lados, vai ter de escolher.",
  ]);
  expect(store.read().problems).toEqual({});
  store.lookAtCode(on, agent, "Servidor");
  await settled();
  end(2, { refused: "codeNotThere" });
  expect(store.read().codes[codeKey(on, agent)]).toEqual({
    not: "Só a conversa vem: a pasta desse projeto não tem Git nesse computador.",
  });
  store.lookAtCode(on, agent, "Servidor");
  await settled();
  end(3, { refused: "noClaudeOnServer" });
  const lacks = store.read().codes[codeKey(on, agent)];
  expect(lacks).toEqual({ not: expect.stringContaining("Claude em “Servidor”") });
});

const field = (it: CodeSeen, hasFolder: boolean, takes = true) =>
  renderToStaticMarkup(
    <CodeField
      seen={it}
      hasFolder={hasFolder}
      isComing
      also={[]}
      takes={takes}
      onTakes={() => {}}
    />,
  );

test("code goes only from a folder of a project, and only if it was seen", () => {
  const seen = {
    folder: "side-project",
    branch: "work",
    seen: tree,
    new: [],
    moreNew: 0,
    others: 0,
    someoneElse: false,
    through: [],
  };
  expect(field(seen, true)).toContain("Trazer também o código");
  expect(field(seen, true, false)).toContain("O código fica onde está.");
  for (const other of [field(seen, false), field("looking", true), field({ not: "x" }, true)])
    expect(other).not.toContain("checkbox");
});

test("a project that is not there is offered, and one that only receives opens apart", async () => {
  const { store, end } = fakeDesk();
  store.lookAtCode(on, agent, "Servidor");
  await settled();
  const seen = { folder: "docs", branch: "work", seen: tree, new: [], moreNew: 0, others: 0 };
  end(1, { code: { ...seen, someoneElse: false, through: [on] } });
  const form: HostForm = {
    kind: "bring",
    agent: {
      kind: "claude",
      id: agent,
      name: "docs-1",
      project: "outro",
      shown: "ready",
      inTerminal: false,
      canStop: true,
      messagesWaiting: 0,
      isMoving: false,
    },
  };
  const drawn = (projects: string[], controls: boolean) =>
    renderToStaticMarkup(
      <HostFormCard
        form={form}
        computer={{ machine: on, name: "Servidor", controls }}
        store={store}
        presets={[]}
        projects={projects}
        onClose={() => {}}
      />,
    );
  const fresh = drawn(["outro-qualquer"], false);
  expect(fresh).toContain('<option value="+" selected="">docs (projeto novo)</option>');
  expect(fresh).toContain("“docs” ainda não existe neste computador.");
  expect(fresh).not.toContain("só recebe");
  const known = drawn(["Docs"], false);
  expect(known).toContain('<option value="=Docs" selected="">Docs</option>');
  expect(known).toContain("Servidor só recebe. Por isso o código abre numa pasta nova");
  expect(drawn(["Docs"], true)).not.toContain("só recebe");
  const made = {
    kind: "claude",
    name: "x",
    preset: "docs",
    project: "docs",
    creates: true,
  } as const;
  expect(wireOf({ kind: "bringHere", on, agent, landing: made })).toEqual({
    bringHere: { from: on, agent, landing: made },
  });
});

test("what orders Claude shows the lines that change, with nothing hidden", () => {
  const change = { path: ".mcp.json", kind: "added", come: 40, go: 1, isCut: true } as const;
  const lines: ClaudeLine[] = [
    { sign: "skips", text: "" },
    { sign: "goes", text: "velho" },
    { sign: "comes", text: "a\u202eb\tc" },
  ];
  const asked: OrdersAsked = {
    secondsLeft: 600,
    changes: [
      { ...change, lines },
      { ...change, path: ".claude/x", kind: "edited", lines: [], come: 0, go: 0, isCut: false },
    ],
  };
  const html = renderToStaticMarkup(
    <OrdersCard
      asked={asked}
      since={0}
      from={ordersLine({ kind: "bringHere", on, agent, landing }, shown)}
      onAccept={() => {}}
      onRefuse={() => {}}
    />,
  );
  for (const words of [
    "a⟨U+202E⟩b\tc",
    'data-sign="comes"',
    "Entra: ",
    "Sai: ",
    "linhas iguais",
    "Arquivo novo · linhas que entram: 40, linhas que saem: 1",
    "Muda só a permissão de executar o arquivo.",
    "Estas mudanças vêm de Servidor.",
    "o agente continua onde está",
  ])
    expect(html).toContain(words);
  expect(html.match(/Mostrado só em parte/g)).toHaveLength(1);
  expect(html).not.toContain("primary");
  expect(untilLastMinute(600, 1000, 1000)).toBe(540_000);
  expect(untilLastMinute(600, 0, 700_000)).toBe(0);
});

test("without Claude there, nothing opens or goes, even with an older list in sight", async () => {
  const { store, end } = fakeDesk();
  const here = {
    agents: [{ sessionId: agent, name: "docs-1" }],
    presets: demoList.presets,
    projects: [],
  };
  const off = () => {
    const drawn = renderToStaticMarkup(
      <HostPanel computer={computer} store={store} here={here as never} />,
    );
    const ofTheHead = drawn.slice(0, drawn.indexOf("host-rows"));
    return ofTheHead.split("disabled").length - 1;
  };
  const looks: [Ended, number][] = [
    [{ agents: demoList }, 0],
    [{ refused: "noClaudeOnServer" }, 2],
    [{ agents: demoList }, 0],
  ];
  for (const [at, [ended, howMany]] of looks.entries()) {
    store.look(computer);
    await settled();
    end(at + 1, ended);
    expect(store.read().lists[on]).toEqual(demoList);
    expect(off()).toBe(howMany);
  }
});

test("a list of before says it is old, counts nobody and gives no orders, until the other answers", async () => {
  const { store, end } = fakeDesk();
  const here = { agents: [], presets: demoList.presets, projects: [] };
  const draws = () =>
    renderToStaticMarkup(<HostPanel computer={computer} store={store} here={here} />);
  store.look(computer);
  await settled();
  end(1, { agents: demoList });
  const fresh = draws();
  expect(fresh).toContain(` · ${demoList.agents.length} agentes`);
  expect(fresh).not.toContain("Podem ter mudado");
  const at = store.read().listedAt[on];
  store.look(computer);
  await settled();
  end(2, "noRoad");
  expect(store.read().listedAt[on]).toBe(at as number);
  const old = draws();
  expect(old).toContain("Vistos há menos de 1 minuto. Podem ter mudado.");
  expect(old).not.toContain(` · ${demoList.agents.length} agentes`);
  expect(old.match(/Tentar de novo/g)).toHaveLength(1);
  expect(old).not.toContain("⚠");
  const rows = old.slice(old.indexOf("host-rows"));
  expect(rows.match(/<button/g)?.length).toBe(rows.match(/disabled=""/g)?.length as number);
  store.look(computer);
  await settled();
  end(3, { agents: demoList });
  expect(draws()).toBe(fresh);
  store.hear({ kind: "path", path: { machine: on, how: "none", lastSeen: null } });
  expect(draws()).toContain("Podem ter mudado");
  store.look(computer);
  await settled();
  end(4, { refused: "noClaudeOnServer" });
  expect(draws()).toContain("⚠");
  store.look(computer);
  await settled();
  end(5, "notSent");
  expect(draws()).not.toContain("⚠");
  await store.ask({ kind: "stop", on, agent }, shown);
  end(6, "notSent");
  expect(draws()).toContain("Não consegui mandar o pedido");
  const then = new Date(1_000_000_000);
  expect(oldLine(1_000_000 - 185, then)).toBe("Vistos há 3 minutos. Podem ter mudado.");
  expect(oldLine(1_000_000 - 7200, then)).toBe("Vistos há 2 horas. Podem ter mudado.");
});
