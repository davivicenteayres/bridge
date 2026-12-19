import { expect, test } from "bun:test";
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
  suggestedName,
  wantsSuggestion,
  type Sheet,
  type SheetActions,
} from "./newSession.ts";

const nothing: SheetActions = {
  choose: () => {},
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

test("the outcome from the core is read whole, or not at all", () => {
  expect(parseOutcome({ outcome: "started", name: "b-side-project" })).toEqual({
    outcome: "started",
    name: "b-side-project",
  });
  expect(parseOutcome({ outcome: "refused", why: "Escolha a pasta do projeto." })).toEqual({
    outcome: "refused",
    why: "Escolha a pasta do projeto.",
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
  expect(sheetTexts.title("windows")).toBe("Nova sessão no Windows");
  expect(sheetTexts.subtitle).toBe(
    "Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista.",
  );
  expect(sheetTexts.folderHint("windows")).toBe("C:\\caminho\\do\\projeto");
  expect(sheetTexts.folderHint("mac")).toBe("/caminho/do/projeto");
  expect(sheetTexts.nameHint("")).toBe("automático");
  expect(sheetTexts.nameHint("b-side-project")).toBe("automático (b-side-project)");
  expect(sheetTexts.inviteNote).toBe(
    "É a primeira coisa que a sessão lê. A Bridge não guarda o convite.",
  );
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
  expect(sheetTexts.opened("b-side-project", "windows")).toBe(
    "A sessão b-side-project abriu em segundo plano no Windows.",
  );
});

test("the preset line says model, effort and window, with ⚡ when it acts alone", () => {
  expect(presetLabel(builder)).toBe("Builder  ⚡");
  expect(presetLabel(reviewer)).toBe("Reviewer");
  expect(startsWith(builder, choices)).toBe("Opus 5.5 · esforço médio · janela 200 mil");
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
  const refused = afterOutcome(asked, { outcome: "refused", why: "Escolha a pasta do projeto." });
  expect(refused.ask).toBeNull();
  expect(refused.problem).toBe("Escolha a pasta do projeto.");
  const opened = afterOutcome(refused, { outcome: "started", name: "b1" });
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
  const page = card(read({ suggested: "b-side-project", folder: "C:\\code\\side-project" }));
  for (const text of [
    "Nova sessão no Windows",
    "Abre em segundo plano, sem janela.",
    "Preset",
    "Builder ⚡",
    "Reviewer",
    "Começa com",
    "Opus 5.5 · esforço médio · janela 200 mil",
    "Age sem pedir confirmação",
    "Pasta",
    "Nome",
    "Convite do canal",
    "A Bridge não guarda o convite.",
    "Cancelar",
    "Abrir",
  ]) {
    expect(page).toContain(text);
  }
  const markup = renderToStaticMarkup(
    <NewSessionCard
      computer="windows"
      sheet={read({ suggested: "b-side-project", folder: "C:\\code\\side-project" })}
      actions={nothing}
      onCancel={() => {}}
    />,
  );
  expect(markup).toContain('placeholder="automático (b-side-project)"');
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
  expect(card(read({ problem: "Escolha a pasta do projeto." }))).toContain(
    "Escolha a pasta do projeto.",
  );
  expect(card(read({ opening: true }))).toContain("Abrindo…");
});

test("the name is only suggested once there is a folder", () => {
  expect(wantsSuggestion("builder", "")).toBe(false);
  expect(wantsSuggestion("builder", "   ")).toBe(false);
  expect(wantsSuggestion("", "C:\\code\\side-project")).toBe(false);
  expect(wantsSuggestion("builder", "C:\\code\\side-project")).toBe(true);
  expect(suggestedName(read({ suggested: "b-" }))).toBe("");
  expect(
    suggestedName(read({ suggested: "b-side-project", folder: "C:\\code\\side-project" })),
  ).toBe("b-side-project");
});
