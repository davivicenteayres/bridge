import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "./App.tsx";
import type { Here } from "./here.ts";
import { RefreshContext, refresher } from "./shell/refresh.ts";
import { tabsShown } from "./shell/tabs.ts";

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };

function text(page: string): string {
  return page.replace(/<[^>]+>/g, " ");
}

test("the app opens in Agentes, with the six tabs in order", () => {
  const page = renderToStaticMarkup(<Shell here={windows} />);
  const titles = [...page.matchAll(/role="tab"[^>]*>([^<]+)/g)].map((match) => match[1]);
  expect(titles).toEqual(["Agentes", "Ponte", "Presets", "Pedidos", "Histórico", "Ajustes"]);
  expect(page).toMatch(/aria-selected="true"[^>]*>Agentes/);
  expect(page).toContain("<h1>Agentes</h1>");
});

test("the pin says which computer the person is on by its name, as the smoke tests read it", () => {
  expect(renderToStaticMarkup(<Shell here={windows} />)).toContain(
    'aria-label="Windows: você está aqui"',
  );
  expect(renderToStaticMarkup(<Shell here={mac} />)).toContain('aria-label="Mac: você está aqui"');
  expect(renderToStaticMarkup(<Shell here={windows} />)).not.toContain("Mac: você está aqui");
  expect(renderToStaticMarkup(<Shell here={{ state: "asking" }} />)).not.toContain(
    "você está aqui",
  );
  expect(renderToStaticMarkup(<Shell here={windows} />)).not.toContain("Você está no");
});

test("a computer the screen can't tell is said in plain words", () => {
  const page = renderToStaticMarkup(<Shell here={{ state: "unknown" }} />);
  expect(page).toContain('class="problem"');
  expect(page).toContain("A Bridge não conseguiu saber em que computador está.");
});

test("the computer the person is on comes first, with the pin", () => {
  const page = text(renderToStaticMarkup(<Shell here={mac} />));
  expect(page.indexOf("Mac")).toBeLessThan(page.indexOf("Windows"));
  expect(page).toContain("você está aqui");
  const fromWindows = text(renderToStaticMarkup(<Shell here={windows} />));
  expect(fromWindows.indexOf(" Windows ")).toBeLessThan(fromWindows.indexOf(" Mac "));
});

test("the footer says it's a demonstration only in the demo, and Channels only when it answers", () => {
  const both = renderToStaticMarkup(
    <Shell here={windows} link="ligado" status={{ demo: true, channels: true }} />,
  );
  expect(both).toContain("Demonstração");
  expect(both).toContain("Mac · conectado");
  expect(both).toContain("Channels conectado");

  const real = renderToStaticMarkup(
    <Shell here={windows} link="ligado" status={{ demo: false, channels: true }} />,
  );
  expect(real).not.toContain("Demonstração");
  expect(real).toContain("Channels conectado");

  const noKiwi = renderToStaticMarkup(
    <Shell here={windows} link="ligado" status={{ demo: false, channels: false }} />,
  );
  expect(noKiwi).not.toContain("Demonstração");
  expect(noKiwi).not.toContain("Channels conectado");
  expect(noKiwi).toContain("Mac · conectado");

  const notYet = renderToStaticMarkup(<Shell here={windows} link="ligado" />);
  expect(notYet).not.toContain("Demonstração");
  expect(notYet).not.toContain("Channels conectado");
  expect(renderToStaticMarkup(<Shell here={mac} />)).toContain("Windows · conectado · visto agora");
});

test("Pedidos has no count and no made-up request before the Mac answers, demo or not", () => {
  for (const demo of [true, false]) {
    const page = renderToStaticMarkup(
      <Shell here={windows} status={{ demo, channels: !demo }} start="requests" />,
    );
    expect(page).not.toMatch(/aria-label="Pedidos, \d/);
    expect(page).not.toContain('class="count"');
    expect(page).not.toContain("side-project");
    expect(page).toContain("Os pedidos de build do Mac aparecem aqui");
  }
});

test("no tab uses a machine word or calls the Windows a PC", () => {
  for (const here of [windows, mac]) {
    for (const tab of tabsShown(false)) {
      const page = text(renderToStaticMarkup(<Shell here={here} start={tab.id} />));
      expect(page).toContain(tab.title);
      for (const word of [/\bPC\b/, /\bWSL\b/, /\bssh\b/i, /modo (jogo|código)/]) {
        expect(page).not.toMatch(word);
      }
    }
  }
});

test("the bridge button names the one who comes, or says how many, as the Mac's does", () => {
  const fromWindows = text(renderToStaticMarkup(<Shell here={windows} start="bridge" />));
  expect(fromWindows).toContain("Procurando o Mac…");
  expect(fromWindows).not.toContain("Trazer o exp pra cá");
  const fromMac = text(renderToStaticMarkup(<Shell here={mac} start="bridge" />));
  expect(fromMac).toContain("Trazer 2 pra cá");
  expect(fromMac).toContain("O rev fica no Windows: nunca sai daqui.");
});

test("Ajustes has one card per group, in order, and the connection names the other computer", () => {
  const page = renderToStaticMarkup(<Shell here={windows} start="settings" />);
  const groups = [...page.matchAll(/<h2>([^<]+)<\/h2>/g)].map((match) => match[1]);
  expect(groups).toEqual([
    "Neste Windows",
    "Agentes",
    "Ponte",
    "Nunca sai daqui",
    "Pastas dos projetos",
    "Conexão com o Mac",
    "No terminal",
    "Log",
    "Aparência",
  ]);
  expect(page).toContain('role="switch"');
});

test("a card over everything covers any tab and takes the screen away from the tabs", () => {
  const page = renderToStaticMarkup(
    <Shell here={windows} start="history" over={<p>Aprovar com o Windows Hello?</p>} />,
  );
  expect(page).toContain('role="dialog"');
  expect(page).toContain('aria-modal="true"');
  expect(page).toContain("Aprovar com o Windows Hello?");
  expect(page).toMatch(/<div class="frame" inert="">/);
  expect(page).toMatch(/<div class="glass over-card" role="dialog"/);
  const plain = renderToStaticMarkup(<Shell here={windows} />);
  expect(plain).not.toContain('role="dialog"');
  expect(plain).not.toContain("inert");
});

test("Atualizar sits right of the tabs, with the hint of the Mac's button", () => {
  const page = renderToStaticMarkup(<Shell here={windows} />);
  expect(page).toMatch(
    /<nav class="top"><div class="tabs".*?<\/div><button[^>]*aria-label="Atualizar"/,
  );
  expect(page).toContain('title="Olhar os computadores agora"');
  expect(page).not.toMatch(/aria-label="Atualizar"[^>]*disabled/);
});

test("while the computers are being looked at, Atualizar stays off", () => {
  const refresh = refresher();
  refresh.join(() => new Promise(() => {}));
  void refresh.now();
  const page = renderToStaticMarkup(
    <RefreshContext value={refresh}>
      <Shell here={windows} />
    </RefreshContext>,
  );
  expect(page).toMatch(/<button[^>]*aria-label="Atualizar"[^>]*disabled=""/);
});
