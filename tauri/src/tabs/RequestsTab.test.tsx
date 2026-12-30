import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { canMove, noMoves, type MoveKind, type Moves } from "../mac/moves.ts";
import { parseMacView, unlinked, type BuildLine, type MacView } from "../mac/macView.ts";
import { readFileSync } from "node:fs";
import {
  BuildCard,
  LEAVE_MS,
  leaveLater,
  nextShown,
  RequestsTab,
  requestTexts,
  waitingBuilds,
  type Later,
} from "./RequestsTab.tsx";

const plain = (page: string) => page.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

const build: BuildLine = {
  request: "req-1",
  repo: "web-server",
  commit: "3f2a9c1e0b",
  command: "test",
  from: "b1",
  channel: "web-server",
  task: "T12",
  waits: "Espera mais 1 min",
  run: null,
  branch: null,
  subject: null,
  asked: null,
};

function view(builds: BuildLine[] | null): MacView {
  return { ...unlinked, link: "live", seen: "agora", builds };
}

function moves(offered: string[], over: Partial<Moves> = {}): Moves {
  return {
    ...noMoves,
    can: (kind: MoveKind) => canMove("live", offered, kind),
    ...over,
  };
}

function button(html: string, text: string): string {
  const found = new RegExp(`<button[^>]*>${text}</button>`).exec(html);
  if (!found) throw new Error(`the card should show ${text}`);
  return found[0];
}

const both = ["build.approve", "build.deny"];

const say = (mac: MacView | null) => plain(renderToStaticMarkup(<RequestsTab mac={mac} />));

test("a build waiting on the Mac shows who asked, what runs and both answers", () => {
  const html = renderToStaticMarkup(<RequestsTab mac={view([build])} moves={moves(both)} />);
  const text = plain(html);
  expect(text).toContain(`${requestTexts.title} ${requestTexts.subtitle}`);
  expect(text).toContain(
    `Comando test Projeto web-server Tarefa T12 Commit 3f2a9c1e0b Pedido por @b1 no Windows Roda como ${requestTexts.runsAs}`,
  );
  expect(html).toContain('class="request-badge"');
  expect(html).toContain("glass card request-build tint-pink");
  expect(text).toContain(`Espera mais 1 min. ${requestTexts.alsoMac}`);
  expect(button(html, "Aprovar")).not.toContain("disabled");
  expect(button(html, "Negar")).not.toContain("disabled");
});

test("the project names the channel only when it is not the project's own, like the Mac", () => {
  const html = renderToStaticMarkup(
    <RequestsTab mac={view([{ ...build, channel: "work" }])} moves={moves(both)} />,
  );
  expect(plain(html)).toContain("Projeto web-server · canal work");
  expect(plain(html)).not.toContain("Canal");
});

test("a newer Mac's build shows what runs, the branch, the subject and when, like the Mac's table", () => {
  const full = {
    ...build,
    run: "swift test",
    branch: "t12-search",
    subject: "Search: ignore accents",
    asked: "há 1 min",
  };
  const html = renderToStaticMarkup(<RequestsTab mac={view([full])} moves={moves(both)} />);
  expect(plain(html)).toContain(
    "Comando swift test Projeto web-server Tarefa T12 · branch t12-search Commit 3f2a9c1e0b · Search: ignore accents Pedido por @b1 no Windows · há 1 min",
  );
});

test("a branch without a task still gets the task row", () => {
  const html = renderToStaticMarkup(
    <RequestsTab mac={view([{ ...build, task: null, branch: "fix" }])} moves={moves(both)} />,
  );
  expect(plain(html)).toContain("Tarefa branch fix Commit");
});

test("a build without a task has no task row", () => {
  const html = renderToStaticMarkup(
    <RequestsTab mac={view([{ ...build, task: null }])} moves={moves(both)} />,
  );
  expect(plain(html)).not.toContain("Tarefa");
});

test("an answer the Mac does not announce keeps its button off, and so does a running one", () => {
  const onlyApprove = renderToStaticMarkup(
    <RequestsTab mac={view([build])} moves={moves(["build.approve"])} />,
  );
  expect(button(onlyApprove, "Negar")).toContain("disabled");
  expect(button(onlyApprove, "Aprovar")).not.toContain("disabled");
  const running = renderToStaticMarkup(
    <RequestsTab mac={view([build])} moves={moves(both, { running: true })} />,
  );
  expect(button(running, "Aprovar")).toContain("disabled");
  expect(button(running, "Negar")).toContain("disabled");
});

test("each state of the Mac says what is going on", () => {
  expect(say(null)).toContain(requestTexts.notLinked);
  expect(say(unlinked)).toContain(requestTexts.notLinked);
  const quiet = "O Mac está ligado, mas não respondeu. A Bridge de lá pode estar desatualizada.";
  expect(say({ ...unlinked, problem: quiet })).toContain(quiet);
  expect(say({ ...unlinked, problem: quiet })).not.toContain(requestTexts.notLinked);
  expect(say(view(null))).toContain(requestTexts.notServed);
  expect(say(view([]))).toContain(requestTexts.none);
  expect(say(view([]))).not.toContain("Aprovar");
});

test("the result of an answer shows under the cards", () => {
  const note = { text: "Negado: o build não roda no Mac.", problem: false };
  const html = renderToStaticMarkup(<RequestsTab mac={view([])} moves={moves(both, { note })} />);
  expect(plain(html)).toContain("Negado: o build não roda no Mac.");
});

test("only whole builds from the core are read", () => {
  const core = {
    link: "live",
    seen: "agora",
    problem: null,
    noAnswer: false,
    status: null,
    background: [],
    inTerminal: [],
    agents: [],
    card: [],
    settings: null,
    starts: [],
    stuck: [],
  };
  expect(parseMacView({ ...core, builds: [build] })?.builds).toEqual([build]);
  expect(
    parseMacView({ ...core, builds: [{ ...build, task: null }] })?.builds?.[0]?.task,
  ).toBeNull();
  expect(parseMacView({ ...core, builds: null })?.builds).toBeNull();
  expect(parseMacView(core)?.builds).toBeNull();
  expect(parseMacView({ ...core, builds: [{ ...build, repo: 3 }] })).toBeNull();
  expect(parseMacView({ ...core, builds: "x" })).toBeNull();
});

test("the tab counts only the builds the Mac says are waiting", () => {
  expect(waitingBuilds(null)).toBe(0);
  expect(waitingBuilds(unlinked)).toBe(0);
  expect(waitingBuilds(view(null))).toBe(0);
  expect(waitingBuilds(view([]))).toBe(0);
  expect(waitingBuilds(view([build, { ...build, request: "req-2" }]))).toBe(2);
});

test("a Mac that does not serve builds is told apart from an old one in one sentence", () => {
  const said = say(view(null));
  expect(said).toContain("Atender pedidos");
  expect(said).toContain("atualize a Bridge do Mac");
});

test("the card the alert opened is marked, and only that one", () => {
  const other: BuildLine = { ...build, request: "req-2", command: "lint" };
  const html = renderToStaticMarkup(<RequestsTab mac={view([build, other])} marked="req-2" />);
  const cards = html.split("<section").slice(1);
  expect(cards).toHaveLength(2);
  expect(cards[0]).not.toContain("marked");
  expect(cards[1]).toContain("request-build marked");
  expect(plain(cards[1] ?? "")).toContain(requestTexts.fromAlert);
  expect(plain(html).split(requestTexts.fromAlert)).toHaveLength(2);
  expect(say(view([build]))).not.toContain(requestTexts.fromAlert);
});

const second: BuildLine = { ...build, request: "req-2", from: "b2" };
const shownOf = (shown: ReturnType<typeof nextShown>) =>
  shown.map((each) => `${each.build.request}${each.leaving ? " sai" : ""}`);

test("a build that leaves stays in its place, fading, while the next one is already there to click", () => {
  const pair = nextShown([], [build, second], true);
  expect(shownOf(pair)).toEqual(["req-1", "req-2"]);
  expect(shownOf(nextShown(pair, [second], false))).toEqual(["req-1 sai", "req-2"]);
  expect(shownOf(nextShown(nextShown(pair, [build], false), [build], false))).toEqual([
    "req-1",
    "req-2 sai",
  ]);
  expect(shownOf(nextShown(pair, [], false))).toEqual(["req-1 sai", "req-2 sai"]);
  expect(shownOf(nextShown(nextShown(pair, [second], false), [build, second], false))).toEqual([
    "req-1",
    "req-2",
  ]);
});

test("with less motion asked for, the card goes at once", () => {
  const pair = nextShown([], [build, second], true);
  expect(shownOf(nextShown(pair, [second], true))).toEqual(["req-2"]);
});

test("the leaving card goes when its fade ends, on the CSS's own clock", () => {
  const tokens = readFileSync(new URL("../design/tokens.css", import.meta.url), "utf8");
  expect(tokens).toContain(`--spring-out-time: ${LEAVE_MS / 1000}s;`);
  const timers: { ms: number; fire: () => void }[] = [];
  let cancelled = 0;
  const later: Later = (then, ms) => {
    timers.push({ ms, fire: then });
    return () => {
      cancelled += 1;
    };
  };
  const dropped: (readonly string[])[] = [];
  const leaving = nextShown(nextShown([], [build, second], true), [second], false);
  const stop = leaveLater(leaving, later, (going) => dropped.push(going));
  expect(timers.map((timer) => timer.ms)).toEqual([LEAVE_MS]);
  expect(dropped).toEqual([]);
  timers[0]?.fire();
  expect(dropped).toEqual([["req-1"]]);
  stop?.();
  expect(cancelled).toBe(1);
  expect(leaveLater(nextShown([], [second], true), later, () => undefined)).toBeUndefined();
  expect(timers.length).toBe(1);
});

test("the leaving card is inert and hidden from screen readers, and the next state shows under it", () => {
  const html = renderToStaticMarkup(
    <BuildCard build={build} moves={moves(both)} marked={false} leaving />,
  );
  expect(html).toStartWith(
    '<section class="glass card request-build leaving tint-pink" aria-label="Pedido de build do @b1" inert="" aria-hidden="true">',
  );
  const live = renderToStaticMarkup(<BuildCard build={build} moves={moves(both)} marked />);
  expect(live).toContain('class="glass card request-build marked tint-pink"');
  expect(live).toStartWith(
    '<section class="glass card request-build marked tint-pink" aria-label="Pedido de build do @b1">',
  );
  expect(renderToStaticMarkup(<RequestsTab mac={view([])} />)).toContain(
    '<div class="request-list"><section class="glass card">',
  );
});
