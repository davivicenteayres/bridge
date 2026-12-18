import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentActions, AgentLine, AgentsState } from "../agents.ts";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import { AgentsTab, AwayCard } from "../tabs/AgentsTab.tsx";
import { BridgeTab } from "../tabs/BridgeTab.tsx";
import type { MacAgent, MacView } from "./macView.ts";
import { MoveNoteLine } from "./MoveNoteLine.tsx";
import {
  canMove,
  moveTexts,
  noMoves,
  noteOf,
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
const everything: MoveKind[] = ["toWindows", "toMac", "stop", "park", "resume"];
const plain = (page: string) => page.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
const nothing: AgentActions = {
  resume: () => {},
  copy: () => {},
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
    parked: null,
    ...over,
  };
}

function agent(name: string, session: string | null): MacAgent {
  return { session, name, role: "builder", project: "side-project", task: null, mood: "working" };
}

function view(over: Partial<MacView> = {}): MacView {
  return {
    link: "live",
    seen: "agora",
    problem: null,
    status: null,
    settings: null,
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
    ...over,
  };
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
    text: "1 de 3 vieram pra cá. Recusado no Windows Hello: nada mudou no Mac.",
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
  expect(html).toContain('aria-label="Parar a sessão web-server-exp no Mac"');
  expect(html).not.toContain("Parar a sessão notas");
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

test("a Windows background session can be sent to the Mac; the Mac's own Agentes never do it", () => {
  const agents: AgentsState = {
    state: "seen",
    view: {
      computer: "windows",
      background: [line({ label: "side-project-b1" })],
      inTerminal: [],
      problem: null,
    },
  };
  const html = renderToStaticMarkup(
    <AgentsTab here={windows} actions={nothing} agents={agents} mac={view()} moves={moves()} />,
  );
  expect(html).toContain('aria-label="Mandar a sessão side-project-b1 pro Mac"');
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

test("the Mac header's button sits on the right, like ＋ Sessão on the Windows", () => {
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={view()} moves={moves()} />);
  expect(html).toMatch(/<button[^>]*class="capsule small head-move"[^>]*>Desligar tudo<\/button>/);
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(css).toMatch(/\.head-move \{\s*margin-left: auto;/);
});
