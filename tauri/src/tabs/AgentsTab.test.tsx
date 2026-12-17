import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentActions, AgentLine, AgentsState } from "../agents.ts";
import type { Here } from "../here.ts";
import { AgentsTab } from "./AgentsTab.tsx";

const windows: Here = { state: "known", computer: "windows" };
const nothing: AgentActions = { stop: () => {}, resume: () => {}, copy: () => {} };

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
    canStop: true,
    canResume: false,
    attachCommand: "claude attach 4c86d518",
    ...over,
  };
}

function seen(background: AgentLine[], inTerminal: AgentLine[] = []): AgentsState {
  return { state: "seen", view: { computer: "windows", background, inTerminal, problem: null } };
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
            canStop: false,
            canResume: true,
            attachCommand: null,
          }),
        ],
        [line({ id: "a-3", label: "exp", inTerminal: true, canStop: false, attachCommand: null })],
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
      agents={seen([line({})])}
      busy={new Set(["a-1"])}
      notes={{ "a-1": { text: "Não achei a sessão a-1.", problem: true } }}
    />,
  );
  expect(page).toMatch(/<button type="button" class="capsule" disabled="">Parar<\/button>/);
  expect(page).toContain('<p class="session-note problem">Não achei a sessão a-1.</p>');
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
