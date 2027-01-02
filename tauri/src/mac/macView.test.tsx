import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { demo } from "../demo.ts";
import type { Here } from "../here.ts";
import { AwayCard } from "../tabs/AgentsTab.tsx";
import { BridgeTab } from "../tabs/BridgeTab.tsx";
import { placeCount } from "../shell/places.ts";
import { speak } from "../words/language.ts";
import {
  freeMemory,
  notLinked,
  parseMacView,
  seenLine,
  statusWords,
  unlinked,
  type MacView,
} from "./macView.ts";

const fromCore = {
  link: "live",
  seen: "agora",
  problem: null,
  noAnswer: false,
  status: {
    bridge: "0.1.0",
    onPower: true,
    lidOpen: true,
    externalDisplay: false,
    memoryUsedBytes: 9_663_676_416,
    memoryTotalBytes: 17_179_869_184,
    availableBytes: 7_516_192_768,
    parkWaitSeconds: 180,
  },
  background: [
    {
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
      opensTerminal: false,
      goesToTerminal: false,
    },
  ],
  inTerminal: [
    {
      id: "9c8d7e6f-0000-4000-8000-00000000a002",
      label: "notas",
      folder: "/Users/dev/code/side-project",
      folderName: "side-project",
      shortId: null,
      sessionId: "9c8d7e6f-0000-4000-8000-00000000a002",
      shown: "working",
      inTerminal: true,
      canResume: false,
      endAction: null,
      attachCommand: null,
      opensTerminal: false,
      goesToTerminal: false,
    },
  ],
  agents: [
    {
      session: "ee55ff66-0000-4000-8000-00000000b003",
      name: "web-server-exp",
      role: "explorer",
      project: "web-server",
      mood: "resting",
    },
  ],
  card: [
    {
      session: "ee55ff66-0000-4000-8000-00000000b003",
      name: "web-server-exp",
      role: "explorer",
      project: "web-server",
      mood: "resting",
      inTerminal: false,
      comes: true,
    },
    {
      session: "9c8d7e6f-0000-4000-8000-00000000a002",
      name: "notas",
      role: null,
      project: "side-project",
      mood: "working",
      inTerminal: true,
      comes: false,
    },
  ],
  starts: [],
  stuck: [],
};

function live(): MacView {
  const view = parseMacView(fromCore);
  if (!view) throw new Error("the core's Mac view should read");
  return view;
}

const stale = (): MacView => ({
  ...live(),
  link: "stale",
  seen: "há 3 min",
  problem: "O elo com o Mac caiu.",
});

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };
const plain = (page: string) => page.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

test("the presets the Mac opens from outside are read, and a wrong one is refused", () => {
  const builder = { id: "builder", name: "Builder", shortcut: "b", role: "builder" };
  expect(parseMacView({ ...fromCore, starts: [builder] })?.starts).toEqual([builder]);
  expect(parseMacView({ ...fromCore, starts: [{ ...builder, role: null }] })?.starts).toEqual([
    { ...builder, role: null },
  ]);
  expect(parseMacView({ ...fromCore, starts: [{ ...builder, id: 7 }] })).toBeNull();
  expect(parseMacView({ ...fromCore, starts: null })).toBeNull();
});

test("the Mac view from the core is read, and anything else is refused", () => {
  const view = live();
  expect(view.status).toEqual({
    onPower: true,
    lidOpen: true,
    parkWaitSeconds: 180,
    availableBytes: 7_516_192_768,
  });
  expect(view.agents).toEqual([
    {
      session: "ee55ff66-0000-4000-8000-00000000b003",
      name: "web-server-exp",
      role: "explorer",
      project: "web-server",
      mood: "resting",
    },
  ]);
  expect(parseMacView({ ...fromCore, link: "maybe" })).toBeNull();
  expect(view.noAnswer).toBe(false);
  expect(parseMacView({ ...fromCore, noAnswer: true })?.noAnswer).toBe(true);
  expect(parseMacView({ ...fromCore, noAnswer: "yes" })).toBeNull();
  const { noAnswer: _dropped, ...withoutNoAnswer } = fromCore;
  expect(parseMacView(withoutNoAnswer)).toBeNull();
  expect(
    parseMacView({ ...fromCore, agents: [{ ...fromCore.agents[0], mood: "happy" }] }),
  ).toBeNull();
  expect(
    parseMacView({ ...fromCore, agents: [{ ...fromCore.agents[0], role: "boss" }] }),
  ).toBeNull();
  expect(parseMacView({ ...fromCore, status: { onPower: "yes", lidOpen: true } })).toBeNull();
  expect(
    parseMacView({ ...fromCore, status: { ...fromCore.status, parkWaitSeconds: "3 min" } }),
  ).toBeNull();
  expect(
    parseMacView({ ...fromCore, status: { ...fromCore.status, parkWaitSeconds: -1 } }),
  ).toBeNull();
  expect(
    parseMacView({ ...fromCore, status: { onPower: true, lidOpen: true } })?.status
      ?.parkWaitSeconds,
  ).toBeNull();
  expect(parseMacView({ ...fromCore, background: [{}] })).toBeNull();
  expect(parseMacView(null)).toBeNull();
});

test("the card says power and lid in words, and only what the Mac told", () => {
  expect(
    statusWords({ onPower: true, lidOpen: true, parkWaitSeconds: 180, availableBytes: null }),
  ).toEqual(["na tomada", "tampa aberta"]);
  expect(
    statusWords({ onPower: false, lidOpen: false, parkWaitSeconds: 180, availableBytes: null }),
  ).toEqual(["na bateria", "tampa fechada"]);
  speak("en");
  const status = { onPower: true, lidOpen: false, parkWaitSeconds: 180, availableBytes: 7.5e9 };
  expect([...statusWords(status), freeMemory(status)]).toEqual([
    "plugged in",
    "lid closed",
    "7.0 GB free",
  ]);
  speak("pt");
  expect(
    statusWords({ onPower: null, lidOpen: null, parkWaitSeconds: null, availableBytes: null }),
  ).toEqual([]);
  expect(statusWords(null)).toEqual([]);
});

test("an old reading says how old it is and why, a live one only when it was seen", () => {
  expect(seenLine(live())).toBe("visto agora");
  expect(seenLine(stale())).toBe("visto há 3 min · O elo com o Mac caiu.");
  expect(seenLine(unlinked)).toBe(notLinked());
  const quiet = "O Mac está ligado, mas não respondeu. A Bridge de lá pode estar desatualizada.";
  expect(seenLine({ ...unlinked, problem: quiet })).toBe(quiet);
  expect(seenLine({ ...unlinked, problem: "O Mac recusou a leitura." })).toBe(
    "O Mac recusou a leitura.",
  );
});

test("the Mac card in Agentes lists the Mac sessions with no button at all", () => {
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={live()} />);
  expect(html).not.toContain("<button");
  const text = plain(html);
  expect(text).toContain("web-server-exp");
  expect(text).toContain("notas");
  expect(text).toContain("no terminal");
  expect(text).toContain("Mac · 1 agente · 1 num terminal");
  expect(text).not.toContain("na tomada");
  expect(text).not.toContain("tampa aberta");
  expect(text).not.toContain("notebook");
  expect(text).toContain("visto agora");
});

test("an old reading in Agentes is marked, never shown as now", () => {
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={stale()} />);
  expect(html).toContain('class="session-notice problem"');
  expect(plain(html)).toContain("visto há 3 min · O elo com o Mac caiu.");
  expect(plain(html)).not.toContain("visto agora");
});

test("with no link, Agentes says so and shows no session", () => {
  const text = plain(renderToStaticMarkup(<AwayCard computer="mac" mac={unlinked} />));
  expect(text).toContain(notLinked());
  expect(text).not.toContain("web-server-exp");
});

test("on the Windows, the Ponte's Mac card comes from the link", () => {
  const text = plain(renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={live()} />));
  expect(text).toContain("web-server-exp");
  expect(text).toContain("na tomada");
  expect(text).toContain("visto agora");
  expect(text).toContain("Trazer o web-server-exp pra cá");
});

test("with no link, the Ponte's Mac card is empty and says why", () => {
  const text = plain(renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={unlinked} />));
  expect(text).toContain(notLinked());
  expect(text).not.toContain("web-server-exp");
  expect(text).toContain("O Mac não responde");
  expect(text).not.toContain("Trazer");
});

test("on the Mac, the Ponte never uses the Mac view for the other card", () => {
  const text = plain(renderToStaticMarkup(<BridgeTab here={mac} demo={demo} mac={live()} />));
  expect(text).not.toContain("web-server-exp");
  expect(text).toContain("b1");
});

function rule(css: string, selector: string): string {
  const start = css.indexOf(`\n${selector} {`);
  if (start < 0) throw new Error(`no rule for ${selector}`);
  return css.slice(start, css.indexOf("}", start));
}

test("the Ponte's Mac header keeps the name beside the icon at any text size, and the pills drop below together", () => {
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={live()} />);
  const title = /<div class="computer-title">(.*?)<\/div>/.exec(
    html.slice(html.indexOf('aria-label="Mac"')),
  );
  expect(plain(title?.[1] ?? "").trim()).toBe("Mac · 1 agente · 1 no terminal · 7,0 GB livres");
  expect(html).toContain(
    '<div class="status-pills"><span class="pill gray">na tomada</span><span class="pill gray">tampa aberta</span></div>',
  );
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(rule(css, ".computer-title")).toContain("max-width: calc(100% - 42px);");
  expect(rule(css, ".computer-title")).not.toContain("nowrap");
  expect(rule(css, ".computer-head")).toContain("flex-wrap: wrap");
});

test("the Ponte has two tall cards of the same size and a middle column as wide as the Mac's", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(rule(css, ".stage")).toContain(
    "grid-template-columns: minmax(0, 1fr) 250px minmax(0, 1fr)",
  );
  expect(rule(css, ".place")).toContain("min-height: 312px");
  expect(rule(css, ".crossing")).toContain("justify-content: flex-start");
  expect(rule(css, ".capsule.small.free-menu")).toContain("background: var(--fill)");
});

test("even if the core sends actions, the Mac card in Agentes has no button", () => {
  const withActions = {
    ...live(),
    background: live().background.map((line) => ({
      ...line,
      canResume: true,
      endAction: "stop" as const,
      attachCommand: "claude attach 5e6f7a8b",
      resumeCommand: "claude --resume 5e6f7a8b-0000-4000-8000-00000000a001",
      opensTerminal: true,
      goesToTerminal: false,
    })),
  };
  const html = renderToStaticMarkup(<AwayCard computer="mac" mac={withActions} />);
  expect(html).not.toContain("<button");
  expect(html).not.toContain("row-menu");
  expect(plain(html)).toContain("web-server-exp");
});

test("the stuck crossings the core read come as cards, and a broken one drops the whole view", () => {
  const card = {
    session: "e2674301-0000-4000-8000-000000000000",
    title: "A travessia do b2 ficou no meio",
    reached: 'O último passo feito foi "Retomando no Mac". A Bridge já desfez parte dela.',
    since: "Começou há 10 min.",
    note: 'O "Devolver ao Windows" se faz na Bridge do Mac, por enquanto.',
  };
  expect(parseMacView({ ...fromCore, stuck: [card] })?.stuck).toEqual([card]);
  expect(parseMacView({ ...fromCore, stuck: [{ ...card, since: 600 }] })).toBeNull();
  expect(parseMacView({ ...fromCore, stuck: undefined })).toBeNull();
});

test("the Mac's sessions on the card are read whole, and a wrong one is refused", () => {
  const view = live();
  expect(
    view.card.map((agent) => [agent.name, agent.project, agent.inTerminal, agent.comes]),
  ).toEqual([
    ["web-server-exp", "web-server", false, true],
    ["notas", "side-project", true, false],
  ]);
  const [first] = fromCore.card;
  expect(parseMacView({ ...fromCore, card: [{ ...first, comes: "yes" }] })).toBeNull();
  expect(parseMacView({ ...fromCore, card: [{ ...first, comes: null }] })).toBeNull();
  expect(parseMacView({ ...fromCore, card: [{ ...first, inTerminal: undefined }] })).toBeNull();
  expect(parseMacView({ ...fromCore, card: undefined })).toBeNull();
});

test("the Mac's free memory reads like the Mac's own card, and only when it came", () => {
  expect(freeMemory(live().status)).toBe("7,0 GB livres");
  expect(freeMemory({ ...unlinked, status: null }.status)).toBeNull();
  expect(
    parseMacView({ ...fromCore, status: { ...fromCore.status, availableBytes: -1 } }),
  ).toBeNull();
  expect(
    parseMacView({ ...fromCore, status: { ...fromCore.status, availableBytes: undefined } })?.status
      ?.availableBytes,
  ).toBeNull();
});

test("the count says the terminal ones apart, like the Mac's header", () => {
  const away = { name: "b1", role: null, project: "p", mood: "working" } as const;
  expect(placeCount([])).toBe("nenhum agente");
  expect(placeCount([away])).toBe("1 agente");
  expect(placeCount([{ ...away, inTerminal: true }])).toBe("1 no terminal");
  expect(placeCount([away, away, { ...away, inTerminal: true }])).toBe("2 agentes · 1 no terminal");
});

test("the Ponte's Mac card shows every session by name, and only the ones that can come are brought", () => {
  const html = renderToStaticMarkup(<BridgeTab here={windows} demo={demo} mac={live()} />);
  const card = html.slice(html.indexOf('aria-label="Mac"'));
  const text = plain(card);
  expect(text).toContain("web-server-exp web-server");
  expect(text).toContain("notas side-project no terminal");
  expect(card.split('<span class="pill gray">no terminal</span>').length).toBe(2);
  expect(plain(html)).toContain("Trazer o web-server-exp pra cá");
});

test("with sessions on the Mac and none that can come, the title does not say there is nobody", () => {
  const onlyTerminal = {
    ...live(),
    agents: [],
    card: live().card.filter((agent) => agent.inTerminal),
  };
  const text = plain(
    renderToStaticMarkup(
      <BridgeTab
        here={windows}
        demo={demo}
        sessions={{
          state: "seen",
          view: { computer: "windows", background: [], inTerminal: [], problem: null },
          now: 0,
        }}
        mac={onlyTerminal}
      />,
    ),
  );
  expect(text).toContain("Seus agentes estão no Mac");
  expect(text).toContain("Nenhum deles pode vir agora: estão num terminal ou parados.");
  expect(text).not.toContain("Nenhum agente no Mac");
  expect(text).not.toContain("Trazer");
});
