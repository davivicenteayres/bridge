import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentActions, AgentLine, AgentsState } from "../agents.ts";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import { AgentsTab, AwayCard, ParkCard } from "../tabs/AgentsTab.tsx";
import type { ModeView, WindowsModeControl } from "../bridge/ModeButtons.tsx";
import { BridgeTab } from "../tabs/BridgeTab.tsx";
import type { MacAgent, MacCardAgent, MacView } from "./macView.ts";
import { MoveNoteLine } from "./MoveNoteLine.tsx";
import {
  actionOf,
  canMove,
  moveTexts,
  noMoves,
  noteOf,
  parkMessage,
  waitWords,
  parseResults,
  parseStep,
  resultNote,
  stepLine,
  type MoveKind,
  type MoveResult,
  type Moves,
} from "./moves.ts";

const windows: Here = { state: "known", computer: "windows" };
const onMac: Here = { state: "known", computer: "mac" };
const everything: MoveKind[] = ["toWindows", "toMac", "stop", "park", "parkNow", "resume"];
const plain = (page: string) => page.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
const nothing: AgentActions = {
  resume: () => {},
  copy: () => {},
  terminal: () => {},
  goToTerminal: () => {},
  end: () => {},
  confirm: () => {},
  cancel: () => {},
};

function moves(over: Partial<Moves> = {}, kinds: MoveKind[] = everything): Moves {
  return { ...noMoves, can: (kind) => kinds.includes(kind), ...over };
}

function line(over: Partial<AgentLine>): AgentLine {
  return {
    id: "5e6f7a8b-0000-4000-8000-00000000a001",
    label: "web-server-exp",
    folder: "/Users/dev/code/web-server",
    folderName: "web-server",
    shortId: "5e6f7a8b",
    sessionId: "5e6f7a8b-0000-4000-8000-00000000a001",
    shown: "waiting",
    inTerminal: false,
    canResume: false,
    endAction: null,
    attachCommand: null,
    resumeCommand: null,
    opensTerminal: false,
    goesToTerminal: false,
    parked: null,
    role: null,
    runningSinceMs: null,
    ...over,
  };
}

function agent(name: string, session: string | null): MacAgent {
  return { session, name, role: "builder", project: "side-project", mood: "working" };
}

function onCard(shown: MacAgent): MacCardAgent {
  return { ...shown, inTerminal: false, comes: true };
}

function view(over: Partial<MacView> = {}): MacView {
  const shown: MacView = {
    link: "live",
    seen: "agora",
    problem: null,
    noAnswer: false,
    status: null,
    settings: null,
    starts: [],
    stuck: [],
    background: [line({})],
    inTerminal: [
      line({
        id: "9c8d7e6f-0000-4000-8000-00000000a002",
        label: "notas",
        sessionId: "9c8d7e6f-0000-4000-8000-00000000a002",
        inTerminal: true,
      }),
    ],
    agents: [
      agent("@b1", "aa11bb22-0000-4000-8000-00000000b001"),
      agent("@b2", "cc33dd44-0000-4000-8000-00000000b002"),
    ],
    card: [],
    ...over,
  };
  return { ...shown, card: over.card ?? shown.agents.map(onCard) };
}

function bringButton(html: string): string {
  const found = /<button[^>]*>Trazer [^<]+ pra cá<\/button>/.exec(html);
  if (!found) throw new Error("the Ponte should show the bring button");
  return found[0];
}

test("a button only shows for what the Mac announced, and only while the link is live", () => {
  expect(canMove("live", ["crossing.toWindows"], "toWindows")).toBe(true);
  expect(canMove("live", ["crossing.toWindows"], "park")).toBe(false);
  expect(canMove("stale", ["crossing.toWindows"], "toWindows")).toBe(false);
  expect(canMove(null, ["mac.park"], "park")).toBe(false);
});

test("only whole answers from the core are read", () => {
  expect(parseResults([{ outcome: "done" }, { outcome: "failed", why: "caiu" }])).toEqual([
    { outcome: "done" },
    { outcome: "failed", why: "caiu" },
  ]);
  expect(parseResults([{ outcome: "failed" }])).toBeNull();
  expect(parseResults([{ outcome: "maybe" }])).toBeNull();
  expect(parseResults({ outcome: "done" })).toBeNull();
  expect(parseStep({ agent: 1, agents: 3, step: "mudando", done: 2, of: 3 })).toEqual({
    agent: 1,
    agents: 3,
    step: "mudando",
    done: 2,
    of: 3,
  });
  expect(parseStep({ agent: "1", agents: 3, step: "mudando", done: 2, of: 3 })).toBeNull();
  expect(noteOf("park", 1, "{}")).toEqual({
    text: "O núcleo respondeu num formato que a tela não conhece.",
    problem: true,
  });
});

test("the result says what changed, and a refusal in a batch says how many came", () => {
  expect(
    resultNote(
      "toWindows",
      3,
      Array.from({ length: 3 }, () => ({ outcome: "done" as const })),
    ),
  ).toEqual({
    text: "Os 3 vieram pra cá.",
    problem: false,
  });
  expect(resultNote("toWindows", 1, [{ outcome: "done" }]).text).toBe("Veio pra cá.");
  expect(resultNote("toWindows", 3, [{ outcome: "done" }, { outcome: "refused" }])).toEqual({
    text: "1 de 3 vieram pra cá. Você recusou o pedido: nada mudou no Mac.",
    problem: true,
  });
  expect(resultNote("stop", 1, [{ outcome: "expired" }]).text).toBe(
    "O pedido venceu antes da aprovação: nada mudou no Mac.",
  );
  expect(resultNote("park", 1, [{ outcome: "failed", why: "O elo com o Mac caiu." }])).toEqual({
    text: "O elo com o Mac caiu.",
    problem: true,
  });
  expect(resultNote("park", 1, [{ outcome: "done" }]).text).toBe("O Mac desligou tudo.");
});

test("in a batch with one Hello, the ones not tried stay on the Mac and are never a failure", () => {
  const answer: MoveResult[] = [
    { outcome: "done" },
    { outcome: "failed", why: "b2 não abriu no Windows." },
    { outcome: "notTried" },
    { outcome: "notTried" },
  ];
  const results = parseResults(answer);
  expect(results).toEqual(answer);
  expect(resultNote("toWindows", 4, results ?? [])).toEqual({
    text: "1 de 4 vieram pra cá. b2 não abriu no Windows. 2 não foram tentados e continuam no Mac.",
    problem: true,
  });
  expect(
    resultNote("toWindows", 2, [{ outcome: "failed", why: "caiu" }, { outcome: "notTried" }]).text,
  ).toBe("0 de 2 vieram pra cá. caiu 1 não foi tentado e continua no Mac.");
});

test("a batch answer this Bridge cannot read never says how many came", () => {
  const results = parseResults([{ outcome: "unread" }]);
  expect(results).toEqual([{ outcome: "unread" }]);
  const note = resultNote("toWindows", 3, results ?? []);
  expect(note).toEqual({ text: moveTexts.unread, problem: true });
  expect(note.text).toContain("não deu pra saber quem veio");
  expect(note.text).not.toContain("de 3 vieram");
});

test("while it runs, the step says which agent of how many", () => {
  expect(stepLine({ agent: 2, agents: 3, step: "mudando", done: 2, of: 3 })).toBe(
    "2 de 3 · mudando (2/3)",
  );
  expect(stepLine({ agent: 1, agents: 1, step: "pronto", done: 3, of: 3 })).toBe("pronto (3/3)");
  const step = { agent: 1, agents: 2, step: "conferindo", done: 1, of: 3 };
  expect(plain(renderToStaticMarkup(<MoveNoteLine moves={moves({ step })} />))).toContain(
    "1 de 2 · conferindo",
  );
});

test("on the Windows, Trazer N pra cá works once the Mac offers the crossing", () => {
  const ready = bringButton(
    renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={view()} moves={moves()} />),
  );
  expect(ready).toContain("Trazer 2 pra cá");
  expect(ready).not.toContain("disabled");
  for (const blocked of [moves({}, ["park"]), moves({ running: true }), noMoves]) {
    expect(
      bringButton(
        renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={view()} moves={blocked} />),
      ),
    ).toContain("disabled");
  }
});

const marked = (agents: unknown, prominent: boolean) => (
  <i data-mode-buttons={`${String(agents)}-${String(prominent)}`} />
);

const ignore = () => {};

function modeControl(mode: ModeView): WindowsModeControl {
  return {
    view: mode,
    progress: null,
    running: false,
    asking: null,
    menuOpen: false,
    onMenu: ignore,
    onCloseMenu: ignore,
    onAsk: ignore,
    onConfirm: ignore,
    onCancelAsk: ignore,
    onWake: ignore,
    onCancelRun: ignore,
    onAnswer: ignore,
    refresh: () => {},
  };
}

test("the Ponte's middle column has the bring button, the time line and the freeing, as the Mac's", () => {
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} mac={view()} moves={moves()} modeButtons={marked} />,
  );
  const column = html.slice(html.indexOf('<div class="crossing">'));
  const windowsCard = html.slice(
    html.indexOf('aria-label="Windows"'),
    html.indexOf('<div class="crossing">'),
  );
  expect(column).toContain("Trazer 2 pra cá");
  expect(plain(column)).toContain(
    "Um de cada vez, cerca de 1 minuto cada um. Ninguém perde o que estava fazendo.",
  );
  expect(column).toContain('data-mode-buttons="counting-false"');
  expect(windowsCard).not.toContain("data-mode-buttons");
  expect(plain(html)).toContain("Seus agentes estão no Mac");
  expect(plain(html)).not.toContain("Traga os agentes do Mac pra cá");
});

test("while the agents come over, the title says how many and the time line steps aside", () => {
  const step = { agent: 1, agents: 2, step: "conferindo", done: 1, of: 3 };
  const text = plain(
    renderToStaticMarkup(
      <BridgeTab here={windows} demo={demo} mac={view()} moves={moves({ running: true, step })} />,
    ),
  );
  expect(text).toContain("Trazendo 2 agentes pro Windows…");
  expect(text).toContain("1 de 2 · conferindo");
  expect(text).not.toContain("1 minuto");
});

test("a free Windows says so in the title, whatever the Mac has", () => {
  const free = modeControl({
    state: "known",
    mode: { free: true, parked: 2, problem: null, turnWaitMinutes: 10 },
  });
  const text = plain(
    renderToStaticMarkup(
      <BridgeTab here={windows} demo={demo} mac={view()} moves={moves()} mode={free} />,
    ),
  );
  expect(text).toContain("O Windows está livre");
});

test("an agent with no session id keeps the bring button off: nothing goes half-asked", () => {
  const mac = view({
    agents: [agent("@b1", "aa11bb22-0000-4000-8000-00000000b001"), agent("@x", null)],
  });
  expect(
    bringButton(
      renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={mac} moves={moves()} />),
    ),
  ).toContain("disabled");
});

test("on the Mac, the Ponte's button stays as it was", () => {
  const html = renderToStaticMarkup(
    <BridgeTab here={onMac} demo={demo} mac={view()} moves={moves()} />,
  );
  expect(bringButton(html)).toContain("disabled");
});

test("the Mac card in Agentes stops a background session and turns the whole Mac off", () => {
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={view()} moves={moves()} />);
  expect(html).toContain('aria-label="Parar o agente web-server-exp no Mac"');
  expect(html).not.toContain("Parar o agente notas");
  expect(plain(html)).toContain("Desligar tudo");
  expect(plain(html)).not.toContain("Religar o Mac");
});

test("with no session on the Mac, the header offers to turn it back on", () => {
  const empty = view({ background: [], inTerminal: [], agents: [] });
  const text = plain(renderToStaticMarkup(<AwayCard computer="mac" mac={empty} moves={moves()} />));
  expect(text).toContain("Religar o Mac");
  expect(text).not.toContain("Desligar tudo");
});

test("buttons stay off while a move runs, and none show when the Mac does not offer them", () => {
  const running = renderToStaticMarkup(
    <AwayCard computer="mac" mac={view()} moves={moves({ running: true })} />,
  );
  expect(running).toMatch(/<button[^>]*disabled[^>]*>Desligar tudo<\/button>/);
  const none = plain(
    renderToStaticMarkup(<AwayCard computer="mac" mac={view()} moves={moves({}, [])} />),
  );
  expect(none).not.toContain("Parar");
  expect(none).not.toContain("Desligar tudo");
});

const agents: AgentsState = {
  state: "seen",
  view: {
    computer: "windows",
    background: [line({ label: "side-project-b1" })],
    inTerminal: [],
    problem: null,
  },
  now: 0,
};

test("a Windows background session can be sent to the Mac; the Mac's own Agentes never do it", () => {
  const html = renderToStaticMarkup(
    <AgentsTab here={windows} actions={nothing} agents={agents} mac={view()} moves={moves()} />,
  );
  expect(html).toContain('aria-label="Mandar o agente side-project-b1 pro Mac"');
  const onTheMac = renderToStaticMarkup(
    <AgentsTab
      here={onMac}
      actions={nothing}
      agents={{ ...agents, view: { ...agents.view, computer: "mac" } }}
      moves={moves()}
    />,
  );
  expect(onTheMac).not.toContain("pro Mac");
});

test("a Windows that never had a Mac offers nothing about it, even with the moves at hand", () => {
  const html = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={agents}
      mac={view()}
      moves={moves()}
      isAlone
    />,
  );
  expect(html).toContain("side-project-b1");
  expect(html).not.toContain("Mac");
});

test("the Mac header's button sits on the right, like + Agente on the Windows", () => {
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={view()} moves={moves()} />);
  expect(html).toMatch(
    /<button[^>]*class="capsule small head-move danger"[^>]*>Desligar tudo<\/button>/,
  );
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(css).toMatch(/\.head-move \{\s*margin-left: auto;/);
  const empty = view({ background: [], inTerminal: [], agents: [] });
  expect(renderToStaticMarkup(<AwayCard computer="mac" mac={empty} moves={moves()} />)).toMatch(
    /<button[^>]*class="capsule small head-move"[^>]*>Religar o Mac<\/button>/,
  );
});

test("a red button is a full red capsule with its own text color, never red on red", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const rules = css.split("\n.capsule.danger {");
  expect(rules.length).toBe(2);
  const body = rules[1]?.slice(0, rules[1].indexOf("}")) ?? "";
  expect(body).toContain("background: var(--red)");
  expect(body).toContain("color: var(--on-red)");
});

test("turning the Mac off asks first, like the Mac: wait for a safe point or stop now", () => {
  const html = renderToStaticMarkup(
    <ParkCard message={parkMessage(2, 1, 180)} canNow onPick={() => {}} onCancel={() => {}} />,
  );
  const text = plain(html);
  expect(text).toContain("Desligar todos os agentes do Mac?");
  expect(text).toContain("Cancelar");
  expect(html).toMatch(/<button[^>]*class="capsule danger"[^>]*>Desligar tudo<\/button>/);
  expect(html).toMatch(
    /<button[^>]*class="capsule danger"[^>]*>Desligar agora, sem esperar<\/button>/,
  );
  const old = plain(
    renderToStaticMarkup(
      <ParkCard
        message={parkMessage(1, 0, 180)}
        canNow={false}
        onPick={() => {}}
        onCancel={() => {}}
      />,
    ),
  );
  expect(old).not.toContain("sem esperar");
});

test("the choice says what stops and what stays, and both kinds ask the Mac for mac.park", () => {
  expect(parkMessage(2, 1, 180)).toStartWith("Os 2 agentes em segundo plano do Mac param");
  expect(parkMessage(2, 1, 180)).toContain("O aberto num terminal fica ligado.");
  expect(parkMessage(1, 3, 180)).toStartWith(
    "O agente em segundo plano do Mac para, e volta de onde parou",
  );
  expect(parkMessage(1, 3, 180)).toContain("Os 3 abertos num terminal ficam ligados.");
  expect(parkMessage(1, 0, 180)).not.toContain("terminal");
  expect(parkMessage(1, 0, 180)).toContain('Com "agora", todos param na hora.');
  expect(actionOf.parkNow).toBe("mac.park");
});

test("the minutes of the wait come from the Mac, and an older Mac gets no number", () => {
  expect(parkMessage(1, 0, 180)).toContain("tem até 3 min pra terminar");
  expect(parkMessage(1, 0, 300)).toContain("tem até 5 min pra terminar");
  expect(parkMessage(1, 0, 90)).toContain("tem até 1 min e 30 s pra terminar");
  expect(parkMessage(1, 0, 45)).toContain("tem até 45 s pra terminar");
  expect(parkMessage(1, 0, null)).toContain("tem um tempo pra terminar");
  expect(waitWords(120)).toBe("2 min");
});

test("the Mac's sessions seen from the Windows carry no running time", () => {
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={view()} moves={moves()} />);
  expect(html).toContain("session-row");
  expect(html).not.toContain("session-running");
});

test("a message goes only to a background agent of a Mac that takes messages", () => {
  const mac = view({
    background: [line({ label: "web-server-exp" })],
    inTerminal: [line({ id: "t", label: "aba", inTerminal: true })],
  });
  const card = (kinds: MoveKind[]) =>
    renderToStaticMarkup(<AwayCard computer="mac" mac={mac} moves={moves({}, kinds)} />);
  const page = card(["message"]);
  expect(page).toContain("Enviar mensagem ao agente web-server-exp");
  expect(page).not.toContain("Enviar mensagem ao agente aba");
  expect(card(everything)).not.toContain("Enviar mensagem");
});
