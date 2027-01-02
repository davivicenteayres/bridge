import { expect, test } from "bun:test";
import outcomes from "../../../Tests/shared/open-outcomes.json";
import { renderToStaticMarkup } from "react-dom/server";
import { choices, preset } from "../presets/fixtures.ts";
import { NewSessionCard } from "./NewSessionSheet.tsx";
import {
  acceptButton,
  acceptFailed,
  acceptWhy,
  accepted,
  afterOutcome,
  copied,
  emptySheet,
  firstPreset,
  parseOutcome,
  presetLabel,
  sheetTexts,
  startsWith,
  stepWhy,
  parseFolders,
  placeOf,
  placeWord,
  withoutTrust,
  type Sheet,
  type SheetActions,
} from "./newSession.ts";

const nothing: SheetActions = {
  choose: () => {},
  put: () => {},
  type: () => {},
  open: () => {},
  accept: () => {},
  copy: () => {},
};

const plain = (page: string) =>
  page
    .replace(/<[^>]+>/g, " ")
    .replace(/&quot;/g, '"')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, " ");

const builder = preset({ skipPermissions: true });
const reviewer = preset({ id: "reviewer", name: "Reviewer", shortcut: "rev" });

function read(over: Partial<Sheet> = {}): Sheet {
  return {
    ...emptySheet,
    presets: { state: "read", list: [reviewer, builder], choices },
    presetId: "builder",
    ...over,
  };
}

function card(sheet: Sheet): string {
  return plain(
    renderToStaticMarkup(
      <NewSessionCard computer="windows" sheet={sheet} actions={nothing} onCancel={() => {}} />,
    ),
  );
}

test("every outcome the core tells is read", () => {
  for (const told of outcomes) expect(parseOutcome(told) as unknown).toEqual(told);
});

test("the outcome from the core is read whole, or not at all", () => {
  const started = { outcome: "started", shortId: "7c5dcf5d", seen: "running" } as const;
  expect(parseOutcome({ ...started, name: "b-side-project" })).toEqual({
    ...started,
    name: "b-side-project",
    note: null,
  });
  expect(parseOutcome({ ...started, name: "b1", note: "Ele abriu sem isso." })).toEqual({
    ...started,
    name: "b1",
    note: "Ele abriu sem isso.",
  });
  expect(parseOutcome({ ...started, name: "b1", seen: "notYet" })).toMatchObject({
    seen: "notYet",
  });
  expect(parseOutcome({ ...started, name: "b1", seen: "maybe" })).toBeNull();
  expect(parseOutcome({ ...started, name: "b1", shortId: null })).toBeNull();
  expect(parseOutcome({ outcome: "refused", why: "Escolha uma pasta." })).toEqual({
    outcome: "refused",
    why: "Escolha uma pasta.",
  });
  expect(
    parseOutcome({ outcome: "needsPerson", step: "acceptBypass", tried: true, command: "x" }),
  ).toEqual({ outcome: "needsPerson", step: "acceptBypass", tried: true, command: "x" });
  expect(
    parseOutcome({ outcome: "needsPerson", step: "trustFolder", tried: false, command: null }),
  ).toEqual({ outcome: "needsPerson", step: "trustFolder", tried: false, command: null });
  for (const wrong of [
    null,
    "started",
    { outcome: "started" },
    { outcome: "started", name: "b1", note: 3 },
    { outcome: "refused", why: 3 },
    { outcome: "needsPerson", step: "other", tried: true, command: null },
    { outcome: "needsPerson", step: "trustFolder", tried: "yes", command: null },
    { outcome: "needsPerson", step: "trustFolder", tried: true, command: 2 },
    { outcome: "opened", name: "x" },
  ]) {
    expect(parseOutcome(wrong)).toBeNull();
  }
});

test("the words are the ones of the Mac sheet", () => {
  expect(sheetTexts.title("windows")).toBe("Novo agente no Windows");
  expect(sheetTexts.subtitle).toBe(
    "Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista.",
  );
  expect(sheetTexts.folderHint("windows")).toBe("C:\\caminho\\do\\projeto");
  expect(sheetTexts.folderHint("mac")).toBe("/caminho/do/projeto");
  expect(sheetTexts.nameHint("")).toBe("automático");
  expect(sheetTexts.nameHint("b-1")).toBe("automático (b-1)");
  expect(sheetTexts.messageNote).toBe("Opcional. Vazia, o agente abre e espera.");
  expect(acceptButton("trustFolder")).toBe("Confiar na pasta e abrir");
  expect(acceptButton("acceptBypass")).toBe("Aceitar o modo sem confirmação e abrir");
  expect(acceptWhy("trustFolder", "windows")).toStartWith(
    "O Claude Code ainda não conhece essa pasta no Windows. Confiar libera",
  );
  expect(acceptWhy("acceptBypass", "windows")).toContain("o Claude Code do Windows ainda não");
  expect(acceptFailed("trustFolder", "windows")).toBe(
    "A Bridge tentou aceitar a pasta por você no Windows e não conseguiu.",
  );
  expect(acceptFailed("acceptBypass", "windows")).toBe(
    "A Bridge tentou aceitar o aviso por você no Windows e não conseguiu.",
  );
  expect(stepWhy("trustFolder", "windows")).toContain("depois que você aceitar a pasta uma vez");
  expect(copied("acceptBypass")).toContain("saia com /exit");
  expect(sheetTexts.opened("b-1", "windows")).toBe(
    "O agente b-1 abriu em segundo plano no Windows.",
  );
  expect(sheetTexts.opened("b-1", "windows", "Ele abriu sem isso.")).toBe(
    "O agente b-1 abriu em segundo plano no Windows. Ele abriu sem isso.",
  );
  for (const [seen, says] of [
    ["notYet", "ainda não começou a rodar"],
    ["failed", "marcou como falha"],
    ["unseen", "não conseguiu confirmar na lista"],
  ] as const) {
    const told = sheetTexts.opened("b-1", "windows", null, seen);
    expect(told).toContain(says);
    expect(told).not.toContain("abriu em segundo plano");
  }
});

test("the preset line says model, effort and window, with ⚡ when it acts alone", () => {
  expect(presetLabel(builder)).toBe("Builder  ⚡");
  expect(presetLabel(reviewer)).toBe("Reviewer");
  expect(startsWith(builder, choices)).toBe("Opus 5.6 · esforço médio · janela 200 mil");
  expect(firstPreset([reviewer, builder])).toBe("builder");
  expect(firstPreset([reviewer])).toBe("reviewer");
  expect(firstPreset([])).toBe("");
});

test("each answer moves the sheet: opened, refused or a step for the person", () => {
  const asked = afterOutcome(read({ opening: true }), {
    outcome: "needsPerson",
    step: "trustFolder",
    tried: false,
    command: null,
  });
  expect(asked.opening).toBe(false);
  expect(asked.ask).toEqual({ step: "trustFolder", tried: false, command: null });
  const noted = { ...asked, note: "Copiei o comando." };
  expect(
    afterOutcome(noted, { outcome: "needsPerson", step: "trustFolder", tried: true, command: "c" })
      .note,
  ).toBe("Copiei o comando.");
  expect(
    afterOutcome(noted, {
      outcome: "needsPerson",
      step: "acceptBypass",
      tried: false,
      command: "c",
    }).note,
  ).toBeNull();
  const refused = afterOutcome(asked, { outcome: "refused", why: "Escolha uma pasta." });
  expect(refused.ask).toBeNull();
  expect(refused.problem).toBe("Escolha uma pasta.");
  const opened = afterOutcome(refused, {
    outcome: "started",
    name: "b1",
    note: null,
    shortId: "7c5dcf5d",
    seen: "running",
  });
  expect(opened.problem).toBeNull();
  expect(accepted(accepted(read(), "trustFolder"), "trustFolder").accepting).toEqual([
    "trustFolder",
  ]);
  expect(accepted(read({ accepting: ["trustFolder"] }), "acceptBypass").accepting).toEqual([
    "trustFolder",
    "acceptBypass",
  ]);
});

test("the sheet draws the bolt as a symbol, and keeps ⚡ only in the preset list, like the Mac", () => {
  const page = renderToStaticMarkup(
    <NewSessionCard computer="windows" sheet={read()} actions={nothing} onCancel={() => {}} />,
  );
  expect(page).toMatch(
    /<span class="warning"><svg class="symbol-icon boltFill"[^>]*>.*?<\/svg> Age sem pedir confirmação<\/span>/,
  );
  expect(page).toMatch(/<option[^>]*>Builder {2}⚡<\/option>/);
  expect(page.replace(/<option[^>]*>.*?<\/option>/g, "")).not.toMatch(/[⚡🔒＋]/u);
});

test("the sheet shows the fields, the chosen preset and the suggested name", () => {
  const page = card(read({ suggested: "b-1", place: { kind: "other" } }));
  for (const text of [
    "Novo agente no Windows",
    "Abre em segundo plano, sem janela.",
    "Preset",
    "Builder ⚡",
    "Reviewer",
    "Começa com",
    "Opus 5.6 · esforço médio · janela 200 mil",
    "Age sem pedir confirmação",
    "Pasta",
    "Nome",
    "Mensagem inicial",
    "Opcional. Vazia, o agente abre e espera.",
    "Cancelar",
    "Abrir",
  ]) {
    expect(page).toContain(text);
  }
  const markup = renderToStaticMarkup(
    <NewSessionCard
      computer="windows"
      sheet={read({ suggested: "b-1", place: { kind: "other" } })}
      actions={nothing}
      onCancel={() => {}}
    />,
  );
  expect(markup).toContain('placeholder="automático (b-1)"');
  expect(markup).toContain('placeholder="C:\\caminho\\do\\projeto"');
  expect(card(read({ presetId: "reviewer" }))).not.toContain("Age sem pedir confirmação");
  expect(card({ ...emptySheet })).toContain("Lendo os presets…");
  expect(card({ ...emptySheet, presets: { state: "failed", why: "sem presets" } })).toContain(
    "sem presets",
  );
});

test("a step the bridge did not try offers the button that accepts and opens", () => {
  const page = card(
    read({ ask: { step: "acceptBypass", tried: false, command: "Set-Location x; claude" } }),
  );
  expect(page).toContain(acceptWhy("acceptBypass", "windows"));
  expect(page).toContain("Aceitar o modo sem confirmação e abrir");
  expect(page).toContain("Tentar de novo");
  expect(page).not.toContain("Copiar o comando");
});

test("a step the bridge tried shows the PowerShell line to copy, and a refusal says why", () => {
  const command = "Set-Location -LiteralPath 'C:\\code\\side-project'; claude";
  const page = card(
    read({ ask: { step: "trustFolder", tried: true, command }, note: copied("trustFolder") }),
  );
  expect(page).toContain(
    `${acceptFailed("trustFolder", "windows")} ${stepWhy("trustFolder", "windows")}`,
  );
  expect(page).toContain(command);
  expect(page).toContain("Copiar o comando");
  expect(page).toContain("Copiei o comando. Cole no PowerShell");
  expect(page).not.toContain("Confiar na pasta e abrir");
  const without = card(read({ ask: { step: "trustFolder", tried: true, command: null } }));
  expect(without).not.toContain("Copiar o comando");
  expect(card(read({ problem: "Escolha uma pasta." }))).toContain("Escolha uma pasta.");
  expect(card(read({ opening: true }))).toContain("Abrindo…");
});

const markup = (sheet: Sheet) =>
  renderToStaticMarkup(
    <NewSessionCard computer="windows" sheet={sheet} actions={nothing} onCancel={() => {}} />,
  );

test("the sheet starts on the standard folder and lists the ones already used, with no path to type", () => {
  const folders = {
    standard: "C:\\Users\\dev\\Bridge",
    used: ["C:\\code\\side-project"],
    problem: null,
  };
  const page = card(read({ folders }));
  expect(page).toContain("Pasta padrão (C:\\Users\\dev\\Bridge)");
  expect(page).toContain("C:\\code\\side-project");
  expect(page).toContain("Outra pasta…");
  expect(markup(read({ folders }))).toContain('<option value="standard" selected="">');
  expect(markup(read({ folders }))).toContain('label="Já usadas no Windows"');
  expect(markup(read({ folders }))).not.toContain(sheetTexts.folderHint("windows"));
  expect(markup(read({ folders, place: { kind: "other" } }))).toContain(
    `placeholder="${sheetTexts.folderHint("windows")}"`,
  );
  expect(card(read({ folders: { ...folders, problem: "não li" } }))).toContain("não li");
  expect(card(read())).toContain("Pasta padrão");
});

test("the folders from the core are read whole, or not at all", () => {
  const folders = { standard: null, used: ["C:\\a"], problem: "x" };
  expect(parseFolders(folders)).toEqual(folders);
  for (const wrong of [null, [], { ...folders, used: [1] }, { ...folders, standard: 2 }, {}])
    expect(parseFolders(wrong)).toBeNull();
});

test("each choice of folder goes and comes back whole", () => {
  for (const place of [
    { kind: "standard" },
    { kind: "used", path: "C:\\used:x" },
    { kind: "other" },
  ] as const)
    expect(placeOf(placeWord(place))).toEqual(place);
});

test("a yes to one folder does not pass to another, and the one to the ⚡ stays", () => {
  const trusted = read({
    accepting: ["trustFolder", "acceptBypass"],
    ask: { step: "trustFolder", tried: true, command: null },
  });
  expect(withoutTrust(trusted).accepting).toEqual(["acceptBypass"]);
  expect(withoutTrust(trusted).ask).toBeNull();
  const bypass = { step: "acceptBypass", tried: false, command: null } as const;
  expect(withoutTrust(read({ ask: bypass })).ask).toEqual(bypass);
});
