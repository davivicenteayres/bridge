import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { HistoryScreen } from "./HistoryScreen.tsx";
import {
  day,
  parseHistory,
  running,
  titleOf,
  type HistoryCard,
  type HistoryState,
} from "./history.ts";
import { speak } from "../words/language.ts";

const plain = (page: string) => page.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

const now = new Date(2026, 11, 17, 21, 30);
const at = (days: number, hour: number, minute = 0) => new Date(2026, 11, 17 - days, hour, minute);

const line = (name: string, state: "returned" | "notSeen" | "pending") => ({
  id: `${name}-id`,
  name,
  project: "side-project",
  sessionId: "aa11bb22-1111-4222-8333-444455556666",
  state,
});

const open: HistoryCard = {
  id: "open",
  startedAt: at(0, 20, 55),
  endedAt: null,
  open: true,
  agents: [line("side-project-b1", "pending"), line("web-server-rev", "pending")],
};
const back: HistoryCard = {
  id: "back",
  startedAt: at(1, 18),
  endedAt: at(1, 21, 10),
  open: false,
  agents: [line("side-project-b1", "returned"), line("docs-exp", "notSeen")],
};
const allBack: HistoryCard = { ...back, id: "all", agents: [line("side-project-b1", "returned")] };
const gaveUp: HistoryCard = {
  id: "gave-up",
  startedAt: at(0, 9, 5),
  endedAt: null,
  open: false,
  agents: [],
};

function render(history: HistoryState, onMac = true): string {
  return renderToStaticMarkup(<HistoryScreen history={history} onMac={onMac} />);
}

test("each time the Windows was freed says when, who was parked and who came back", () => {
  const page = plain(
    render({ state: "seen", history: { sessions: [open, back, gaveUp], problems: [] }, now }),
  );
  expect(page).toContain("Cada vez que o Windows foi liberado, quem estava rodando e quem voltou");
  expect(page).toContain("Desde hoje 20:55 · o Windows ainda está livre");
  expect(page).toContain("2 agentes esperando");
  expect(page).toContain("ontem 18:00 → ontem 21:10 · 3 h 10 min");
  expect(page).toContain("1 de 2 voltaram");
  expect(page).toContain("hoje 09:05 · terminou sem retomar");
  expect(page).toContain("Nenhum agente rodava");
  expect(page).toContain("side-project-b1 side-project voltou");
  expect(page).toContain("docs-exp side-project sem sinal");
  expect(page).toContain("web-server-rev side-project esperando");
});

test("the summary is green when everyone came back, orange when someone did not, gray while waiting", () => {
  const page = render({
    state: "seen",
    history: { sessions: [allBack, back, open], problems: [] },
    now,
  });
  expect(page).toContain('class="history-summary green">1 de 1 voltaram');
  expect(page).toContain('class="history-summary orange">1 de 2 voltaram');
  expect(page).toContain('class="history-summary secondary">2 agentes esperando');
  expect(page).toContain('title="claude --resume aa11bb22-1111-4222-8333-444455556666"');
});

test("with nothing yet the page says the Windows was never freed, and how it gets freed here", () => {
  const empty: HistoryState = { state: "seen", history: { sessions: [], problems: [] }, now };
  const mac = plain(render(empty, true));
  expect(mac).toContain("O Windows ainda não foi liberado nenhuma vez");
  expect(mac).toContain("Aparece aqui cada vez que ele for liberado.");
  const windows = plain(render(empty, false));
  expect(windows).toContain("O Windows ainda não foi liberado nenhuma vez");
  expect(windows).toContain("Aparece aqui cada vez que ele for liberado pela Bridge.");
  expect(windows).not.toContain("kb-mode");
});

test("problems, reading and a failure are said at the top", () => {
  const problem = "Não consegui fechar as entradas abertas do histórico: x";
  expect(
    plain(render({ state: "seen", history: { sessions: [], problems: [problem] }, now })),
  ).toContain(problem);
  expect(plain(render({ state: "looking" }))).toContain("Lendo o histórico…");
  expect(render({ state: "failed", why: "deu errado" })).toContain('class="problem">deu errado');
});

test("days and spans read like the Mac Bridge", () => {
  expect(day(at(0, 7, 4), now)).toBe("hoje 07:04");
  expect(day(at(1, 23, 59), now)).toBe("ontem 23:59");
  expect(day(at(3, 8), now)).toMatch(/^.+ 08:00$/);
  expect(day(at(3, 8), now)).not.toContain("ontem");
  expect(running(30)).toBe("agora");
  const lasting = (ms: number): string =>
    titleOf({ ...gaveUp, endedAt: new Date(gaveUp.startedAt.getTime() + ms) }, now);
  expect(lasting(59_000)).toEndWith(" · menos de 1 min");
  expect(lasting(60_000)).toEndWith(" · 1 min");
  expect(running(45 * 60)).toBe("45 min");
  expect(running(2 * 3600)).toBe("2 h");
  expect(running(26 * 3600)).toBe("1 d 2 h");
  expect(titleOf({ ...gaveUp, open: true }, now)).toBe(
    "Desde hoje 09:05 · o Windows ainda está livre",
  );
});

test("what comes from the core is checked before it becomes a screen", () => {
  const good = {
    sessions: [
      {
        id: "x",
        startedAt: "2026-12-17T20:00:00Z",
        endedAt: "2026-12-17T21:00:00Z",
        open: false,
        agents: [line("b1", "returned")],
      },
    ],
    problems: [],
  };
  expect(parseHistory(good)?.sessions[0]?.endedAt?.toISOString()).toBe("2026-12-17T21:00:00.000Z");
  expect(parseHistory({ ...good, problems: [1] })).toBeNull();
  expect(
    parseHistory({ sessions: [{ ...good.sessions[0], open: "não" }], problems: [] }),
  ).toBeNull();
  expect(
    parseHistory({ sessions: [{ ...good.sessions[0], endedAt: "ontem" }], problems: [] }),
  ).toBeNull();
  expect(
    parseHistory({
      sessions: [{ ...good.sessions[0], agents: [{ ...line("b1", "returned"), state: "gone" }] }],
      problems: [],
    }),
  ).toBeNull();
  expect(parseHistory(null)).toBeNull();
});

test("in English the history says the same, and the hours stay as they are", () => {
  speak("en");
  const history = { sessions: [open, back, gaveUp], problems: [] };
  const page = plain(render({ state: "seen", history, now }));
  speak("pt");
  expect(page).toContain("Since today 20:55 · Windows is still paused");
  expect(page).toContain("2 agents waiting");
  expect(page).toContain("yesterday 18:00 → yesterday 21:10 · 3 h 10 min");
  expect(page).toContain("1 of 2 came back");
  expect(page).not.toMatch(/agente|hoje|ontem|voltou/);
});
