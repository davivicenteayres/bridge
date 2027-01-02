import { awakeNote } from "../host/awake.ts";
import type { ReactNode } from "react";
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import type { AgentLine, AgentsState } from "../agents.ts";
import type { AgentCount } from "../bridge/windowsMode.ts";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import {
  BridgeTab,
  herePlace,
  inTerminalHere,
  isOnThePonte,
  looking,
  SameFolderCard,
} from "./BridgeTab.tsx";
import { unlinked, type MacView } from "../mac/macView.ts";
import { nameParts } from "../shell/MiddleName.tsx";
import type { OtherPlace } from "./whereAgentsAre.ts";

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
    endAction: "stop",
    attachCommand: "claude attach 4c86d518",
    resumeCommand: null,
    opensTerminal: false,
    goesToTerminal: false,
    parked: null,
    role: null,
    runningSinceMs: null,
    ...over,
  };
}

function seen(background: AgentLine[], inTerminal: AgentLine[] = []): AgentsState {
  return {
    state: "seen",
    view: { computer: "windows", background, inTerminal, problem: null },
    now: 0,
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

test("the character comes from the session name the core read", () => {
  const named = line({ label: "side-project-rev", role: "reviewer" });
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([named])} />,
  );
  expect(card(html, "Windows")).toContain("character role-reviewer working");
  expect(plain(card(html, "Windows"))).toContain("side-project-rev");
});

test("who came from elsewhere is told inside this computer's card, and the rest waits for a touch", () => {
  const awake = awakeNote(2, "pluggedIn");
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([line({})])} awake={awake} />,
  );
  const mine = card(html, "Windows");
  expect(plain(mine)).toContain("Não dorme enquanto 2 agentes de fora estão aqui.");
  expect(mine).toMatch(/<details[^>]*>.*tampa/);
  expect(mine).not.toContain("<details open");
  expect(mine.indexOf("<details")).toBeGreaterThan(mine.indexOf('class="tokens"'));
});

test("an agent that has just arrived joins the ones already in this computer's card", () => {
  const arrived = [
    { id: "x", name: "web-server-b1", role: "builder", project: "web-server", mood: "working" },
  ] as const;
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([line({})])} arrived={arrived} />,
  );
  const mine = plain(card(html, "Windows"));
  expect(mine).toContain("Windows · 2 agentes");
  expect(mine).toContain("web-server-b1");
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
  expect(isOnThePonte(line({ shown: "ready" }))).toBe(true);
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
  expect(inTerminalHere(sessions)).toBe(1);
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
  expect(card(first, "Windows")).toContain(`<p class="secondary empty">${looking()}</p>`);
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
      problem: "Não li os agentes do terminal.",
    },
    now: 0,
  };
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} sessions={partial} />);
  expect(card(html, "Windows")).toContain("Não li os agentes do terminal.");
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
    now: 0,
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
  expect(there).toContain(`<p class="secondary empty">${looking()}</p>`);
  expect(there).not.toContain('class="token"');
  expect(plain(html)).toContain("Procurando o Mac…");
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
  expect(html).toContain(
    '<b class="middle-name" title="work-web-server-reviewer-2"><span class="hidden-text">work-web-server-reviewer-2</span><span class="name-start" aria-hidden="true">work-web-server-re</span><span aria-hidden="true">viewer-2</span></b>',
  );
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const start = css.indexOf("\n.token b {");
  expect(start).toBeGreaterThanOrEqual(0);
  const name = css.slice(start, css.indexOf("}", start));
  expect(name).toContain("white-space: nowrap");
  expect(name).toContain("text-overflow: ellipsis");
  const token = css.slice(css.indexOf("\n.token {"), css.indexOf("}", css.indexOf("\n.token {")));
  expect(token).toContain("min-width: 84px");
  expect(token).not.toMatch(/\n  width:/);
  const cut = css.slice(
    css.indexOf("\n.name-start {"),
    css.indexOf("}", css.indexOf("\n.name-start {")),
  );
  expect(cut).toContain("text-overflow: ellipsis");
  expect(cut).toContain("min-width: 0");
});

test("a long name keeps its end apart, whole again when joined, and a short one is not split", () => {
  const names = ["b1", "b2", "b3"].map((end) => `loja-de-bicicletas-painel-${end}`);
  expect(new Set(names.map((name) => nameParts(name).end)).size).toBe(3);
  for (const name of [...names, "bicicletas 🚲🚲🚲🚲🚲🚲🚲🚲🚲"]) {
    const { start, end } = nameParts(name);
    expect(start + end).toBe(name);
    expect(Array.from(end)).toHaveLength(8);
  }
  expect(nameParts("side-project-b1")).toEqual({ start: "side-project-b1", end: "" });
});

test("a stuck crossing the Mac reported shows as an orange card on the Windows Ponte, with no button to undo it here", () => {
  const stuck: MacView = {
    ...unlinked,
    link: "live",
    stuck: [
      {
        session: "e2674301-0000-4000-8000-000000000000",
        title: "A travessia do b2 ficou no meio",
        reached: 'O último passo feito foi "Retomando no Mac". A Bridge já desfez parte dela.',
        since: "Começou há 10 min.",
        note: 'O "Devolver ao Windows" se faz na Bridge do Mac, por enquanto.',
      },
    ],
  };
  const html = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([])} mac={stuck} />,
  );
  const shown = html.slice(html.indexOf('aria-label="A travessia do b2 ficou no meio"'));
  expect(shown.startsWith('aria-label="A travessia do b2 ficou no meio"')).toBe(true);
  expect(html).toContain("tint-orange");
  expect(html.indexOf("A travessia do b2 ficou no meio")).toBeLessThan(
    html.indexOf('class="stage"'),
  );
  expect(html).toContain("Retomando no Mac");
  expect(html).toContain("Começou há 10 min.");
  expect(html).toContain("se faz na Bridge do Mac, por enquanto.");
  expect(html).not.toMatch(/<button[^>]*>[^<]*Devolver ao Windows/);
  const none = renderToStaticMarkup(
    <BridgeTab here={windows} demo={demo} sessions={seen([])} mac={{ ...stuck, stuck: [] }} />,
  );
  expect(none).not.toContain("ficou no meio");
  const onTheMac = renderToStaticMarkup(
    <BridgeTab here={mac} demo={demo} sessions={seen([])} mac={stuck} />,
  );
  expect(onTheMac).not.toContain("ficou no meio");
});

const visitor = {
  session: "ee55ff66-0000-4000-8000-00000000b003",
  name: "exp",
  role: "explorer" as const,
  project: "web-server",
  mood: "resting" as const,
  inTerminal: false,
  comes: true,
};
const busyMac: MacView = { ...unlinked, link: "live", card: [visitor] };

const under = (keepsMine: boolean, other: ReactNode = <p>o painel do Mac</p>) =>
  renderToStaticMarkup(
    <BridgeTab
      here={windows}
      demo={demo}
      sessions={seen([])}
      mac={busyMac}
      modeButtons={marked}
      isAway
      keepsMine={keepsMine}
      other={other}
    />,
  );

test("with the Mac linked only through the account, the buttons of this Windows stay under its panel", () => {
  const html = under(true);
  expect(html.indexOf("data-mode-buttons")).toBeGreaterThan(html.indexOf("o painel do Mac"));
  expect(html).toContain("O Mac está ligado pela internet");
  expect(under(false)).not.toContain("data-mode-buttons");
});

test("before bringing, the bridge says who else works in that folder and asks", () => {
  const terminal = { ...visitor, session: "", name: "b5", comes: false, inTerminal: true };
  const near = (project: string) =>
    renderToStaticMarkup(
      <BridgeTab
        here={windows}
        demo={demo}
        sessions={seen([])}
        mac={{ ...busyMac, card: [visitor, { ...terminal, project }] }}
        modeButtons={marked}
      />,
    );
  const warning = `O b5 também trabalha na pasta do ${visitor.name} e fica no Mac. As mudanças sem commit dos dois vêm com o ${visitor.name}.`;
  expect(near(visitor.project)).toContain(warning);
  expect(near("outro")).not.toContain("também trabalha");
  const asked = renderToStaticMarkup(
    <SameFolderCard lines={[warning]} onBring={() => undefined} onCancel={() => undefined} />,
  );
  for (const word of [warning, "Cancelar", "Trazer mesmo assim"]) expect(asked).toContain(word);
});

test("away from home, nothing under the panel brings an agent over the bridge of home", () => {
  expect(under(true, null)).toContain("Trazer");
  expect(under(true)).not.toContain("Trazer");
});

test("with no other computer, joining one is the main button, and freeing this one is quiet", () => {
  const weights: boolean[] = [];
  const page = (over: { isAlone: boolean; others?: readonly OtherPlace[] }) =>
    renderToStaticMarkup(
      <BridgeTab
        here={windows}
        demo={demo}
        sessions={seen([line({})])}
        modeButtons={(_, prominent) => {
          weights.push(prominent);
          return null;
        }}
        isHomeClosed
        onJoin={() => {}}
        {...over}
      />,
    );
  const join = 'class="capsule primary big join-first">Juntar computador</button>';
  const alone = page({ isAlone: true });
  expect(alone).toContain(join);
  expect(alone.indexOf(join)).toBeGreaterThan(alone.indexOf("Nenhum outro computador ainda"));
  expect(page({ isAlone: false })).not.toContain(join);
  const torre: OtherPlace = { name: "Torre", agents: 0 };
  expect(page({ isAlone: true, others: [torre] })).not.toContain(join);
  expect(weights).toEqual([false, true, true]);
});
