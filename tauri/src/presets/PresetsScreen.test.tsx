import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { choices, preset } from "./fixtures.ts";
import { readFileSync } from "node:fs";
import { readTexts, skipTexts } from "./PresetEditor.tsx";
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

function render(presets: PresetsState, onMac = true, channels = true): string {
  return renderToStaticMarkup(
    <PresetsScreen presets={presets} actions={nothing} onMac={onMac} channels={channels} />,
  );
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
  expect(text).toContain("Opus 5.6 · médio · 200 mil");
  expect(page).toContain('<svg class="symbol-icon boltFill"');
  expect(page).toContain('<svg class="symbol-icon lockFill"');
  expect(page).not.toMatch(/[⚡🔒＋]/u);
  expect(page).toContain('title="Pode abrir de outro computador"');
  expect(text).toContain("Escreve código e roda testes");
  expect(text).toContain("os agentes viram b-1, b-2, b-3…");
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

const drawn = (openFromOthers: boolean, onMac: boolean) =>
  render({ state: "seen", presets: [{ ...mine, openFromOthers }], choices }, onMac);
const switchIs = (on: boolean) =>
  `role="switch" aria-checked="${on}" aria-label="Pode abrir de outro computador"`;

test("a yes given to the Windows at home is not a yes to the other computers", () => {
  const old = drawn(false, true);
  expect(old).toContain(switchIs(true));
  expect(plain(old)).toContain("Hoje, só o Windows de casa.");
  expect(plain(old)).toContain("Permitir também os outros computadores");
  expect(drawn(false, false)).toContain(switchIs(false));
  expect(plain(drawn(false, false))).toContain("Só abre por aqui.");
  for (const onMac of [true, false]) {
    expect(drawn(true, onMac)).toContain(switchIs(true));
    expect(plain(drawn(true, onMac))).toContain("Os seus outros computadores podem abrir");
    expect(plain(drawn(true, onMac))).not.toContain("Permitir também");
  }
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

test("every action button of the editor is a capsule, like in the other tabs", () => {
  const page = render({ state: "seen", presets: [mine], choices });
  for (const label of ["Apagar", "Duplicar", "Salvar"]) {
    expect(page).toMatch(new RegExp(`<button[^>]* class="capsule[ "][^>]*>${label}</button>`));
  }
  expect(page).toMatch(/class="capsule danger"[^>]*>Apagar</);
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

test("the context window shows the marks under the bar, with the chosen one, like the Mac", () => {
  const page = render({ state: "seen", presets: [preset({ contextWindow: 600_000 })], choices });
  expect(page).toContain('aria-valuetext="600 mil"');
  const marks = page.slice(page.indexOf('class="window-marks"'));
  for (const mark of ["200 mil", "400 mil", "800 mil", "1 milhão"])
    expect(marks).toContain(`<span>${mark}</span>`);
  expect(marks).toContain('<span class="chosen">600 mil</span>');
  expect(page).not.toContain('class="window-value"');
  const between = render({ state: "seen", presets: [preset({ contextWindow: 650_000 })], choices });
  expect(between).toContain('<span class="window-value">650 mil</span>');
  expect(between).not.toContain('class="chosen"');
});

test("the tool chips are words, not code, and the ones left out are struck through, like the Mac", () => {
  const lean = render({ state: "seen", presets: [preset({ tools: "lean" })], choices });
  expect(lean).not.toContain("tool-chip mono");
  for (const tool of [...choices.leanTools, "context7"]) {
    expect(lean).toContain(`<li class="tool-chip">${tool}</li>`);
  }
  for (const off of ["Skills", "Artifacts", "outros MCPs"]) {
    expect(lean).toContain(
      `<li class="tool-chip off">${off}<span class="hidden-text">, fora</span></li>`,
    );
  }
  const full = render({ state: "seen", presets: [preset({ tools: "full" })], choices });
  for (const tool of ["todas as ferramentas", "Skills", "todos os MCPs"]) {
    expect(full).toContain(`<li class="tool-chip">${tool}</li>`);
  }
  expect(full).not.toContain("tool-chip off");
});

test("the list is one card per preset, like the Mac, with a dashed button for a new one", () => {
  const page = render({ state: "seen", presets: [preset(), mine], choices });
  const list = page.slice(page.indexOf('<section class="preset-list"'), page.indexOf("</section>"));
  expect(list).toContain('aria-label="Presets"');
  expect(
    list.match(/<button type="button" class="preset-card" aria-pressed="(true|false)"/g),
  ).toEqual([
    '<button type="button" class="preset-card" aria-pressed="true"',
    '<button type="button" class="preset-card" aria-pressed="false"',
  ]);
  expect(list).not.toContain('class="glass');
  expect(list).toContain('<button type="button" class="preset-new"><svg class="symbol-icon plus"');
  expect(list).toContain("</svg> Novo preset</button>");
  expect(list).toContain(
    '<span class="bolt" role="img" title="Age sem pedir confirmação" aria-label="Age sem pedir confirmação"><svg class="symbol-icon boltFill"',
  );
  expect(list).not.toContain("pill orange");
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

test("the Channels role shows only to who uses the Channels", () => {
  const seen: PresetsState = { state: "seen", presets: [mine], choices };
  expect(render(seen, false, true)).toContain('aria-label="No Channels"');
  const without = plain(render(seen, false, false));
  expect(without).not.toMatch(/channels|canais|kiwi/iu);
});

const box = (over: Parameters<typeof preset>[0]) => {
  const page = render({ state: "seen", presets: [preset(over)], choices });
  const button = page.match(/<button[^>]*aria-label="Pode consultar arquivos fora da pasta"[^>]*>/);
  return { button: button?.[0] ?? "", text: plain(page).replaceAll("&quot;", '"') };
};

test("reading outside the folder is off, says what it reaches when on, and is locked on by the bolt", () => {
  const off = box({});
  expect(off.button).toContain('aria-checked="false"');
  expect(off.button).not.toContain("disabled");
  expect(off.text).toContain(readTexts.off);
  const on = box({ readOutside: true });
  expect(on.button).toContain('aria-checked="true"');
  expect(on.text).toContain(readTexts.on);
  const bolt = box({ skipPermissions: true });
  expect(bolt.button).toContain('aria-checked="true"');
  expect(bolt.button).toContain('disabled=""');
  expect(bolt.text).toContain(readTexts.locked);
});

test("both Bridges say the same about acting alone and reading outside the folder", () => {
  const swift = readFileSync(
    new URL("../../../Sources/BridgeCore/Presets.swift", import.meta.url),
    "utf8",
  );
  for (const text of Object.values(readTexts)) {
    expect(swift).toContain(`"${text.replaceAll('"', '\\"')}"`);
  }
  const screen = readFileSync(
    new URL("../../../Sources/KiwiBridge/PresetsView.swift", import.meta.url),
    "utf8",
  );
  for (const text of Object.values(skipTexts)) expect(screen).toContain(`"${text}"`);
});
