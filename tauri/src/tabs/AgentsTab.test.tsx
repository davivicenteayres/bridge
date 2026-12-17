import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentActions, AgentLine, AgentsState, Asking } from "../agents.ts";
import type { Here } from "../here.ts";
import { AgentsTab, EndCard } from "./AgentsTab.tsx";

const windows: Here = { state: "known", computer: "windows" };
const nothing: AgentActions = {
  resume: () => {},
  copy: () => {},
  end: () => {},
  confirm: () => {},
  cancel: () => {},
};

function line(over: Partial<AgentLine>): AgentLine {
  return {
    id: "a-1",
    label: "side-project-b1",
    folder: "C:\\Users\\dev\\code\\side-project",
    folderName: "side-project",
    shortId: "4c86d518",
    sessionId: "a-1",
    shown: "working",
    inTerminal: false,
    canResume: false,
    endAction: "Parar",
    attachCommand: "claude attach 4c86d518",
    parked: null,
    runningSinceMs: null,
    ...over,
  };
}

function seen(background: AgentLine[], inTerminal: AgentLine[] = []): AgentsState {
  return {
    state: "seen",
    view: { computer: "windows", background, inTerminal, problem: null },
    now: Date.UTC(2026, 11, 17, 12),
  };
}

const plain = (page: string) => page.replace(/<[^>]+>/g, " ");

function render(agents: AgentsState): string {
  return plain(
    renderToStaticMarkup(<AgentsTab here={windows} actions={nothing} agents={agents} />),
  );
}

test("the sessions of this computer show with their state and buttons", () => {
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen(
        [
          line({}),
          line({
            id: "a-2",
            label: "web-server-rev",
            shown: "asleep",
            canResume: true,
            endAction: "Tirar da lista",
            attachCommand: null,
          }),
        ],
        [line({ id: "a-3", label: "exp", inTerminal: true, endAction: null, attachCommand: null })],
      )}
    />,
  );
  const text = plain(page);
  expect(text).toContain("Em segundo plano");
  expect(text).toContain("Abertas num terminal");
  expect(text).toContain("2 sessões em segundo plano · 1 no terminal.");
  expect(text).toContain("trabalhando");
  expect(text).toContain("dormindo");
  expect(text).toContain("no terminal");
  expect(page.match(/>Parar</g)?.length).toBe(1);
  expect(page.match(/>Tirar da lista</g)?.length).toBe(1);
  expect(page.match(/>Retomar</g)?.length).toBe(1);
  expect(page).toContain(
    'aria-label="Copiar o comando que abre a sessão side-project-b1 no Windows"',
  );
  expect(text.indexOf("Windows")).toBeLessThan(text.indexOf("Mac"));
  expect(text).toContain("você está aqui");
  expect(page).toContain("＋ Sessão");
});

test("a button for a session being changed waits, and a note says how it went", () => {
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([line({ shown: "asleep", canResume: true })])}
      busy={new Set(["a-1"])}
      notes={{ "a-1": { text: "Não achei a sessão a-1.", problem: true } }}
    />,
  );
  expect(page).toMatch(/<button type="button" class="capsule" disabled="">Retomar<\/button>/);
  expect(page).toMatch(/<button type="button" class="capsule" disabled="">Parar<\/button>/);
  expect(page).toContain('<p class="session-note problem">Não achei a sessão a-1.</p>');
});

test("a parked session says who brings it back, with no Retomar or Parar", () => {
  const why =
    'Estacionado enquanto o Windows está livre. Volta de onde parou quando você tocar em "Religar o Windows", na Ponte.';
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([line({ shown: "asleep", canResume: false, endAction: null, parked: why })])}
    />,
  );
  expect(page).toContain('<span class="pill gray">estacionado</span>');
  expect(page).not.toContain("dormindo");
  expect(page).not.toContain(">Retomar<");
  expect(page).not.toContain(">Parar<");
  expect(page).toContain(`<p class="session-note tertiary">${why.replaceAll('"', "&quot;")}</p>`);
});

test("looking, an empty list, a problem and a failure each say so", () => {
  expect(render({ state: "looking" })).toContain("Olhando as sessões…");
  expect(render(seen([]))).toContain("Nenhuma sessão aqui.");
  expect(
    render({
      state: "seen",
      view: {
        computer: "windows",
        background: [],
        inTerminal: [],
        problem: "Não achei o Claude Code nesse computador.",
      },
      now: 0,
    }),
  ).toContain("Não achei o Claude Code nesse computador.");
  expect(
    render({ state: "failed", why: "O núcleo respondeu num formato que a tela não conhece." }),
  ).toContain("O núcleo respondeu num formato que a tela não conhece.");
});

test("the other computer waits for the link, without made-up sessions", () => {
  const text = plain(
    renderToStaticMarkup(<AgentsTab here={windows} actions={nothing} agents={seen([])} />),
  );
  expect(text).toContain(
    "As sessões do Mac aparecem aqui quando as duas Bridges estiverem ligadas.",
  );
  expect(text).not.toContain("exp");
});

const asking: Asking = {
  line: line({}),
  confirmation: {
    title: "Parar a sessão side-project-b1?",
    action: "Parar",
    message:
      "A sessão para no Windows e sai da lista. O assento de @b1 no canal side-project fica livre.",
  },
};

test("the confirmation says what happens to the seat and offers Cancelar first", () => {
  const card = renderToStaticMarkup(<EndCard asking={asking} actions={nothing} />);
  expect(plain(card)).toContain("Parar a sessão side-project-b1?");
  expect(plain(card)).toContain("O assento de @b1 no canal side-project fica livre.");
  expect(card.indexOf(">Cancelar<")).toBeLessThan(card.indexOf(">Parar<"));
  expect(card).toContain('<button type="button" class="capsule danger">Parar</button>');
});

test("the confirmation is a modal dialog only while it asks", () => {
  const open = renderToStaticMarkup(
    <AgentsTab here={windows} actions={nothing} agents={seen([line({})])} asking={asking} />,
  );
  expect(open).toContain('<dialog class="ask-dialog">');
  const closed = renderToStaticMarkup(
    <AgentsTab here={windows} actions={nothing} agents={seen([line({})])} />,
  );
  expect(closed).not.toContain("<dialog");
});

test("how a stop went stays on the card after the line leaves the list", () => {
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([])}
      notice={{
        text: "A sessão side-project-b1 saiu da lista do Windows. O assento de @b1 ficou livre.",
        problem: false,
      }}
    />,
  );
  expect(page).toContain(
    '<p class="session-notice" role="status">A sessão side-project-b1 saiu da lista do Windows. O assento de @b1 ficou livre.</p>',
  );
  const stuck = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([])}
      notice={{ text: "O assento de @b1 ficou segurado, sem sessão.", problem: true }}
    />,
  );
  expect(stuck).toContain('class="session-notice problem"');
});

test("a running session says for how long in the Mac's words, a sleeping or parked one says –, and the Mac's lines say nothing", () => {
  const since = Date.UTC(2026, 11, 17, 12) - (2 * 3600 + 5 * 60) * 1000;
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([
        line({ id: "a-1", runningSinceMs: since }),
        line({ id: "a-2", label: "side-project-b2", runningSinceMs: null, shown: "asleep" }),
      ])}
    />,
  );
  expect(plain(page)).toContain("2 h 5 min");
  expect(page).toContain('title="Há quanto tempo este agente está rodando"');
  expect(page.match(/session-running/g)?.length).toBe(2);
  expect(plain(page)).toContain("side-project-b2  side-project  –");
});
