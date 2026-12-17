import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentLine, AgentsState } from "../agents.ts";
import type { AgentCount } from "../bridge/windowsMode.ts";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import { BridgeTab, herePlace, isOnThePonte, looking } from "./BridgeTab.tsx";

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };

function line(over: Partial<AgentLine>): AgentLine {
  return {
    id: "a-1",
    label: "work-web-server-b1",
    folder: "C:\\Users\\dev\\code\\work\\web-server",
    folderName: "web-server",
    shortId: "4c86d518",
    sessionId: "a-1",
    shown: "working",
    inTerminal: false,
    canResume: false,
    endAction: "Parar",
    attachCommand: "claude attach 4c86d518",
    parked: null,
    ...over,
  };
}

function seen(background: AgentLine[], inTerminal: AgentLine[] = []): AgentsState {
  return {
    state: "seen",
    view: { computer: "windows", background, inTerminal, problem: null },
  };
}

function card(html: string, name: string): string {
  const start = html.indexOf(`aria-label="${name}"`);
  if (start < 0) throw new Error(`no card for ${name}`);
  const next = html.indexOf('<div class="crossing">', start);
  return html.slice(start, next < 0 ? undefined : next);
}

function marked(agents: AgentCount, prominent: boolean) {
  return <i data-mode-buttons={`${agents}-${prominent}`} />;
}

function plain(html: string): string {
  return html.replaceAll(/<[^>]+>/g, " ").replaceAll(/\s+/g, " ");
}

test("the Windows card shows the sessions of the core, never the demonstration ones", () => {
  const sessions = seen([
    line({ id: "a-1", label: "work-web-server-b1" }),
    line({ id: "a-2", label: "work-web-server-rev", shown: "needsYou" }),
  ]);
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} sessions={sessions} />);
  const mine = plain(card(html, "Windows"));
  expect(mine).toContain("Windows · 2 agentes");
  expect(mine).toContain("work-web-server-b1");
  expect(mine).toContain("work-web-server-rev");
  expect(mine).toContain("web-server");
  expect(mine).not.toContain("sem tarefa");
  for (const invented of ["Busca nas notas", "Exportar em PDF", "Revisão do PR #88"]) {
    expect(html).not.toContain(invented);
  }
});

test("with no session here the card says nenhum agente and invents nobody", () => {
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} sessions={seen([])} />);
  const mine = card(html, "Windows");
  expect(plain(mine)).toContain("Windows · nenhum agente");
  expect(mine).not.toContain('class="token"');
});

test("only a background session in the middle of its work is on the Ponte", () => {
  expect(isOnThePonte(line({ shown: "working" }))).toBe(true);
  expect(isOnThePonte(line({ shown: "waiting" }))).toBe(true);
  expect(isOnThePonte(line({ shown: "needsYou" }))).toBe(true);
  for (const shown of ["asleep", "stopped", "failed", "unknown"] as const) {
    expect(isOnThePonte(line({ shown }))).toBe(false);
  }
  expect(isOnThePonte(line({ shown: "working", inTerminal: true }))).toBe(false);
  const sessions = seen(
    [
      line({ id: "a-1", label: "side-project-b1" }),
      line({ id: "a-2", label: "side-project-parada", shown: "stopped" }),
      line({ id: "a-3", label: "side-project-dormindo", shown: "asleep", parked: "estacionada" }),
    ],
    [line({ id: "a-4", label: "side-project-terminal", inTerminal: true })],
  );
  const place = herePlace("windows", sessions).place;
  expect(place.agents.map((agent) => agent.name)).toEqual(["side-project-b1"]);
  expect(place.kind).toBe("torre");
});

test("the count the free-the-Windows question gets is the real one", () => {
  const one = seen([line({}), line({ id: "a-2", label: "side-project-parada", shown: "stopped" })]);
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={one} modeButtons={marked} />,
  );
  expect(html).toContain('data-mode-buttons="1-true"');
  const empty = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([])} modeButtons={marked} />,
  );
  expect(empty).toContain('data-mode-buttons="0-true"');
});

test("two sessions with the same name are both shown", () => {
  const twins = seen([line({ id: "a-1" }), line({ id: "a-2" })]);
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} sessions={twins} />);
  expect(card(html, "Windows").match(/class="token"/g)?.length).toBe(2);
});

test("while the core is looking the card says so, and a failure is said as a problem", () => {
  const first = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={{ state: "looking" }} />,
  );
  expect(card(first, "Windows")).toContain(`<p class="secondary empty">${looking}</p>`);
  expect(card(first, "Windows")).not.toContain('class="token"');
  const failed = renderToStaticMarkup(
    <BridgeTab
      here={windows}
      demo={demo}
      sessions={{ state: "failed", why: "O claude não respondeu." }}
    />,
  );
  expect(card(failed, "Windows")).toContain(
    '<p class="session-notice problem">O claude não respondeu.</p>',
  );
  const partial: AgentsState = {
    state: "seen",
    view: {
      computer: "windows",
      background: [line({})],
      inTerminal: [],
      problem: "Não li as sessões do terminal.",
    },
  };
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} sessions={partial} />);
  expect(card(html, "Windows")).toContain("Não li as sessões do terminal.");
  expect(card(html, "Windows")).toContain("work-web-server-b1");
});

test("on the Mac, the Mac card is the one that shows this computer's sessions", () => {
  const sessions: AgentsState = {
    state: "seen",
    view: {
      computer: "mac",
      background: [line({ label: "side-project-exp", folderName: "side-project" })],
      inTerminal: [],
      problem: null,
    },
  };
  const html = renderToStaticMarkup(<BridgeTab here={mac} demo={demo} sessions={sessions} />);
  const mine = plain(card(html, "Mac"));
  expect(mine).toContain("Mac · 1 agente");
  expect(mine).toContain("side-project-exp");
  expect(herePlace("mac", sessions).place.kind).toBe("notebook");
});

test("before the Mac answers, the Mac card invents nobody either", () => {
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} sessions={seen([])} />);
  const there = html.slice(html.indexOf('aria-label="Mac"'));
  expect(there).toContain(`<p class="secondary empty">${looking}</p>`);
  expect(there).not.toContain('class="token"');
  expect(plain(html)).toContain("Nenhum agente pra trazer.");
  expect(html).not.toContain("exp");
});

test("the mode buttons hear counting while the card looks, and unseen when it could not read", () => {
  const first = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={{ state: "looking" }} modeButtons={marked} />,
  );
  expect(first).toContain('data-mode-buttons="counting-true"');
  const failed = renderToStaticMarkup(
    <BridgeTab
      here={windows}
      demo={demo}
      sessions={{ state: "failed", why: "O claude não respondeu." }}
      modeButtons={marked}
    />,
  );
  expect(failed).toContain('data-mode-buttons="unseen-true"');
});

test("an agent's name stays on one line, whole in the title, and the token grows before it cuts", () => {
  const long = line({ label: "work-web-server-reviewer-2" });
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([long])} />,
  );
  expect(html).toContain('<b title="work-web-server-reviewer-2">work-web-server-reviewer-2</b>');
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const start = css.indexOf("\n.token b {");
  expect(start).toBeGreaterThanOrEqual(0);
  const name = css.slice(start, css.indexOf("}", start));
  expect(name).toContain("white-space: nowrap");
  expect(name).toContain("text-overflow: ellipsis");
  const token = css.slice(css.indexOf("\n.token {"), css.indexOf("}", css.indexOf("\n.token {")));
  expect(token).toContain("min-width: 84px");
  expect(token).not.toMatch(/\n  width:/);
});
