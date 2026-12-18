import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { choices, preset } from "./fixtures.ts";
import { PresetsScreen } from "./PresetsScreen.tsx";
import type { PresetActions, PresetsState } from "./presets.ts";

const nothing: PresetActions = {
  save: async () => null,
  create: async () => "não",
  duplicate: async () => "não",
  reset: async () => null,
  remove: async () => null,
};

const plain = (page: string) => page.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

function render(presets: PresetsState, onMac = true): string {
  return renderToStaticMarkup(<PresetsScreen presets={presets} actions={nothing} onMac={onMac} />);
}

const mine = preset({
  builtIn: false,
  channelsRole: null,
  id: "docs",
  name: "Docs",
  openFromOutside: true,
  skipPermissions: true,
});

test("the list shows every preset with its line and marks, and the first one opens", () => {
  const page = render({ state: "seen", presets: [preset(), mine], choices });
  const text = plain(page);
  expect(text).toContain("Builder");
  expect(text).toContain("Docs");
  expect(text).toContain("Opus 5.5 · médio · 200 mil");
  expect(text).toContain("⚡");
  expect(page).toContain('title="Pode abrir pelo Windows"');
  expect(text).toContain("Escreve código e roda testes");
  expect(text).toContain("os agentes viram b1, b2, b3…");
  expect(text).not.toContain("não salvo");
  expect(text).not.toContain("Voltar ao ccd");
  expect(text).not.toContain("Apagar");
  expect(text).toContain("Novo preset");
});

test("a built-in away from the ccd offers Voltar ao ccd", () => {
  const moved = preset({ effort: "xhigh" });
  expect(plain(render({ state: "seen", presets: [moved], choices }))).toContain("Voltar ao ccd");
});

test("a preset you made can be deleted, not reset", () => {
  const text = plain(render({ state: "seen", presets: [mine], choices }));
  expect(text).toContain("Apagar");
  expect(text).toContain("Criado por você");
  expect(text).not.toContain("Voltar ao ccd");
});

test("the Windows switch shows only on the Mac", () => {
  const onMac = render({ state: "seen", presets: [mine], choices }, true);
  expect(onMac).toContain('aria-label="Pode abrir pelo Windows"');
  expect(plain(onMac)).toContain("neste Mac, numa das Pastas dos projetos");
  const onWindows = render({ state: "seen", presets: [mine], choices }, false);
  expect(onWindows).not.toContain('aria-label="Pode abrir pelo Windows"');
  expect(onWindows).not.toContain("Pelo Windows");
});

test("the switches say their state, and acting without asking is orange", () => {
  const page = render({ state: "seen", presets: [mine], choices });
  expect(page).toContain('aria-label="Agir sem pedir confirmação" class="switch"');
  expect(page).toMatch(/role="switch" aria-checked="true" aria-label="Agir sem pedir confirmação"/);
  expect(page).toContain('class="orange-text"');
  expect(plain(page)).toContain("O agente roda comandos sozinho.");
});

test("Salvar starts off, with nothing changed", () => {
  const page = render({ state: "seen", presets: [preset()], choices });
  expect(page).toMatch(
    /<button type="button" class="capsule primary" disabled="">Salvar<\/button>/,
  );
});

test("every action button is a capsule, like in the other tabs", () => {
  const page = render({ state: "seen", presets: [mine], choices });
  for (const label of ["Novo preset", "Apagar", "Duplicar", "Salvar"]) {
    expect(page).toMatch(new RegExp(`<button[^>]* class="capsule[ "][^>]*>${label}</button>`));
  }
  expect(page).toMatch(/class="capsule danger"[^>]*>Apagar</);
  expect(page).toMatch(/class="capsule add"[^>]*>Novo preset</);
  expect(page).not.toContain("prominent");
});

test("while reading and on a failure the page says so", () => {
  expect(plain(render({ state: "looking" }))).toContain("Lendo os presets…");
  const failed = render({ state: "failed", why: "Não consegui ler os presets: x" });
  expect(failed).toContain('class="problem"');
  expect(plain(failed)).toContain("Não consegui ler os presets: x");
});

test("no machine words on the page", () => {
  const text = plain(render({ state: "seen", presets: [preset(), mine], choices }));
  for (const word of ["PC", "WSL", "ssh", "modo jogo", "modo código"]) {
    expect(text).not.toContain(word);
  }
});

test("like the Mac, the page has no line under its title, and the sentence about presets sits under the list", () => {
  const page = render({ state: "seen", presets: [preset(), mine], choices });
  expect(page).toMatch(/<header class="page-head"><h1>Presets<\/h1><\/header>/);
  const column = page.slice(page.indexOf('<div class="preset-column">'));
  expect(column.indexOf("Novo preset")).toBeLessThan(
    column.indexOf("Um preset diz como o agente nasce."),
  );
  expect(column.indexOf("Um preset diz como o agente nasce.")).toBeLessThan(
    column.indexOf('class="preset-side"'),
  );
  const failed = render({ state: "failed", why: "O arquivo dos presets não abriu." });
  expect(failed).toContain('<p class="problem">O arquivo dos presets não abriu.</p>');
  expect(failed).not.toContain("Um preset diz");
});
