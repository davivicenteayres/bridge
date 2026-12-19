import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentActions, AgentLine, AgentsState, Asking } from "../agents.ts";
import type { Here } from "../here.ts";
import { AgentsTab, CopyMenu, EndCard } from "./AgentsTab.tsx";

const windows: Here = { state: "known", computer: "windows" };
const nothing: AgentActions = {
  resume: () => {},
  copy: () => {},
  terminal: () => {},
  goToTerminal: () => {},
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
    resumeCommand: null,
    opensTerminal: false,
    goesToTerminal: false,
    parked: null,
    role: null,
    runningSinceMs: null,
    seat: null,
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
  expect(text).toContain("2 agentes no Windows.");
  expect(text).toMatch(/Windows\s+· 2 sessões · 1 num terminal/);
  expect(text).not.toContain("torre");
  expect(text).toMatch(/Mac\s+As sessões do Mac aparecem aqui/);
  expect(text).toContain("trabalhando");
  expect(text).toContain("dormindo");
  expect(text).toContain("no terminal");
  expect(page).toMatch(
    /<span class="pill green"><svg class="state-icon play"[^]*?<\/svg>trabalhando<\/span>/,
  );
  expect(page).toMatch(
    /<span class="pill gray"><svg class="state-icon moon"[^]*?<\/svg>dormindo<\/span>/,
  );
  expect(page).toMatch(
    /<span class="pill gray"><svg class="state-icon terminal"[^]*?<\/svg>no terminal<\/span>/,
  );
  expect(page.match(/title="Parar"/g)?.length).toBe(1);
  expect(page.match(/title="Tirar da lista"/g)?.length).toBe(1);
  expect(page.match(/title="Retomar"/g)?.length).toBe(1);
  expect(page).toContain(
    'aria-label="Tirar da lista a sessão web-server-rev" title="Tirar da lista"',
  );
  expect(page).toContain(
    'aria-label="Mais opções da sessão side-project-b1" aria-haspopup="menu" aria-expanded="false">⋯</button>',
  );
  expect(page.match(/aria-haspopup="menu"/g)?.length).toBe(3);
  expect(page).not.toContain(">Copiar comando<");
  expect(page).not.toContain('role="menu"');
  expect(text.indexOf("Windows")).toBeLessThan(text.indexOf("Mac"));
  expect(text).toContain("você está aqui");
  expect(page).toMatch(/<svg class="symbol-icon plus"[^>]*>.*?<\/svg> Sessão</);
  expect(page).not.toMatch(/[⚡🔒＋]/u);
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
  expect(page).toMatch(/aria-label="Retomar a sessão [^"]+" title="Retomar" disabled="">/);
  expect(page).toMatch(/aria-label="Parar a sessão [^"]+" title="Parar" disabled="">/);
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
  expect(page).not.toContain('title="Retomar"');
  expect(page).not.toContain('title="Parar"');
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

test("a session with a channels seat shows its character, @name, task and when it needs you", () => {
  const seat = {
    handle: "wren",
    channel: "side-project",
    task: { id: "T7", title: "Lista de sessões" },
    needsPerson: false,
    waiting: null,
  };
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([
        line({ role: "builder", seat }),
        line({
          id: "a-2",
          label: "side-project-rev",
          role: "reviewer",
          shown: "waiting",
          seat: {
            ...seat,
            handle: "owl",
            task: null,
            needsPerson: true,
            waiting: "Espera uma resposta sua no canal side-project (pergunta #31).",
          },
        }),
        line({ id: "a-3", label: "web-server-exp" }),
      ])}
    />,
  );
  expect(page).toContain('class="character role-builder working"');
  expect(page).toContain('class="character role-reviewer needsYou"');
  expect(page).toContain('class="character role-none working"');
  expect(page).toContain(
    'title="side-project-b1 · @wren no canal side-project">side-project-b1</b>',
  );
  expect(page).toContain('<span class="secondary session-role">Builder</span>');
  expect(page).toContain('<span class="secondary session-role">Reviewer</span>');
  expect(page).toContain('<span class="secondary session-role">–</span>');
  expect(page).toContain(
    '<span class="session-task" title="T7 · Lista de sessões">Lista de sessões</span>',
  );
  expect(page).toContain('<span class="session-task secondary">sem tarefa</span>');
  expect(page).toMatch(
    /<span class="pill orange" title="Espera uma resposta sua no canal side-project \(pergunta #31\)."><svg class="state-icon exclamation"[^]*?<\/svg>precisa de você<\/span>/,
  );
  expect(page).not.toContain("</svg>esperando<");
  expect(plain(page)).not.toContain("@web-server");
  expect(page.match(/session-role/g)?.length).toBe(3);
});

test("+ Sessão opens the sheet when the tab has somewhere to open it", () => {
  const off = renderToStaticMarkup(
    <AgentsTab here={windows} agents={seen([])} actions={nothing} />,
  );
  expect(off).toMatch(
    /<button type="button" class="capsule add" disabled=""><svg class="symbol-icon plus"[^>]*>.*?<\/svg> Sessão<\/button>/,
  );
  const on = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      agents={seen([])}
      actions={nothing}
      onNew={() => {}}
      sheet={<p>folha aberta</p>}
    />,
  );
  expect(on).toMatch(
    /<button type="button" class="capsule add"><svg class="symbol-icon plus"[^>]*>.*?<\/svg> Sessão<\/button>/,
  );
  expect(on).toContain("folha aberta");
  expect(on).not.toContain("Chega na próxima versão");
});

test("a session that opens in the terminal has the button beside the menu", () => {
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([
        line({ opensTerminal: true }),
        line({ id: "a-2", label: "web-server-rev", opensTerminal: false }),
      ])}
    />,
  );
  expect(page).toContain(
    '<button type="button" class="capsule icon-only" aria-label="Abrir a sessão side-project-b1 no terminal do Windows" title="Abrir no terminal"><svg class="action-icon terminal"',
  );
  expect(page).not.toContain("Abrir a sessão web-server-rev no terminal");
  expect(page.match(/title="Abrir no terminal"/g)?.length).toBe(1);
  expect(page.match(/aria-haspopup="menu"/g)?.length).toBe(2);
});

test("a session open in a terminal on Windows has the button that goes to its terminal", () => {
  const open = line({
    id: "a-3",
    label: "exp",
    sessionId: "9e0f1a2b-0000-4000-8000-000000000002",
    inTerminal: true,
    endAction: null,
    attachCommand: null,
    goesToTerminal: true,
  });
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([line({})], [open, line({ id: "a-4", label: "other", inTerminal: true })])}
    />,
  );
  expect(page).toContain(
    '<button type="button" class="capsule icon-only" aria-label="Ir pro terminal da sessão exp no Windows" title="Ir pro terminal"><svg class="action-icon terminal"',
  );
  expect(page.match(/title="Ir pro terminal"/g)?.length).toBe(1);
});

function rule(css: string, selector: string): string {
  const start = css.indexOf(`\n${selector} {`);
  if (start < 0) throw new Error(`no rule for ${selector}`);
  return css.slice(start, css.indexOf("}", start));
}

test("a row is one line like the Mac's: aligned columns, then the buttons with just an icon", () => {
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      agents={seen([line({ opensTerminal: true, canResume: true })])}
    />,
  );
  const row = /<div class="session-line">(.*?)<\/li>/.exec(page)?.[1] ?? "";
  const info = row.indexOf('<div class="session-info">');
  const name = row.indexOf('class="session-name"');
  const buttons = row.indexOf('<div class="session-buttons">');
  expect(info).toBeGreaterThanOrEqual(0);
  expect(name).toBeGreaterThan(info);
  expect(buttons).toBeGreaterThan(name);
  expect(row.slice(info, buttons)).not.toContain("<button");
  expect(row.slice(buttons).match(/<button/g)?.length).toBe(4);
  expect(row.slice(buttons).match(/class="capsule icon-only"/g)?.length).toBe(3);
  expect(row.slice(buttons).match(/<svg class="action-icon/g)?.length).toBe(3);
  const cells = ["session-name", "session-role", "session-folder", "session-task", "session-pills"];
  const at = cells.map((cell) => row.indexOf(cell));
  expect(at.every((place) => place > info && place < buttons)).toBe(true);
  expect(at.toSorted((a, b) => a - b)).toEqual(at);
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(rule(css, ".session-line")).not.toContain("flex-wrap");
  expect(rule(css, ".session-info")).toContain("display: grid");
  expect(rule(css, ".session-info")).toContain("grid-template-columns");
  expect(rule(css, ".session-info")).toContain("min-width: 0");
  expect(rule(css, ".session-buttons")).toContain("flex: none");
  expect(rule(css, ".capsule.icon-only")).toContain("width: 30px");
});

test("the ⋯ menu lists the copies like the Mac's, each with what it copies", () => {
  const full = line({ resumeCommand: "claude --resume a-1" });
  const open = renderToStaticMarkup(
    <CopyMenu line={full} open onToggle={() => {}} onClose={() => {}} onCopy={() => {}} />,
  );
  expect(open).toContain('aria-expanded="true"');
  const items = [...open.matchAll(/role="menuitem" title="([^"]*)">([^<]*)</g)].map((match) => [
    match[2],
    match[1],
  ]);
  expect(items).toEqual([
    ["Copiar comando de abrir", "claude attach 4c86d518"],
    ["Copiar a pasta", "C:\\Users\\dev\\code\\side-project"],
    ["Copiar sessão do Claude", "a-1"],
    ["Copiar comando de retomar", "claude --resume a-1"],
  ]);
  const closed = renderToStaticMarkup(
    <CopyMenu line={full} open={false} onToggle={() => {}} onClose={() => {}} onCopy={() => {}} />,
  );
  expect(closed).not.toContain('role="menu"');
  expect(closed).toContain('aria-expanded="false"');
});

test("the demo opens only the first background session's menu, for the print", () => {
  const page = renderToStaticMarkup(
    <AgentsTab
      here={windows}
      actions={nothing}
      menuFirst
      agents={seen(
        [line({}), line({ id: "a-2", label: "web-server-rev" })],
        [line({ id: "a-3", label: "exp", inTerminal: true })],
      )}
    />,
  );
  expect(page.match(/role="menu"/g)?.length).toBe(1);
  const first = page.indexOf('role="menu"');
  expect(first).toBeGreaterThan(page.indexOf("side-project-b1"));
  expect(first).toBeLessThan(page.indexOf("web-server-rev"));
});

test("the menu sits over the next card, solid enough to read, right under its button", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(rule(css, ".row-menu")).toContain("position: relative");
  const menu = rule(css, '.row-menu [role="menu"]');
  expect(menu).toContain("position: absolute");
  expect(menu).toContain("right: 0");
  expect(menu).toContain("background: var(--menu-surface)");
  const tokens = readFileSync(new URL("../design/tokens.css", import.meta.url), "utf8");
  expect(tokens).toContain("--menu-surface: light-dark(rgb(250 250 252), rgb(38 38 44));");
  expect(menu).not.toContain("color-mix");
  expect(menu).not.toContain("var(--glass)");
  expect(menu).not.toContain("backdrop-filter");
  expect(rule(css, '.glass:has(.row-menu [role="menu"])')).toContain("z-index");
  expect(rule(css, '.session-row:has(.row-menu [role="menu"])')).toContain("z-index: 1");
  expect(rule(css, '.row-menu [role="menuitem"]')).toContain("white-space: nowrap");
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
  expect(page).toMatch(
    /side-project-b2<\/b>.*?<span class="secondary session-running"[^>]*>–<\/span>/,
  );
});
