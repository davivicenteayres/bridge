import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import type { Here } from "../here.ts";
import { SettingsScreen, SettingsTab } from "../tabs/SettingsTab.tsx";
import { FirstQuestion, firstAnswers } from "./FirstQuestion.tsx";
import { firstAsk, parseSaved, settingsGroups, texts, type SettingsView } from "./settings.ts";

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };
const read = (
  accepts: boolean | null,
  extra: Partial<{ saving: boolean; problem: string }> = {},
): SettingsView => ({
  state: "read",
  saved: { acceptsWarnings: accepts },
  saving: extra.saving ?? false,
  problem: extra.problem ?? null,
});

function page(view: SettingsView, here: Here = windows, startOpen = false): string {
  return renderToStaticMarkup(
    <SettingsScreen here={here} view={view} onAccepts={() => {}} startOpen={startOpen} />,
  );
}

function plain(html: string): string {
  return html.replace(/<[^>]+>/g, " ").replace(/&#x27;/g, "'");
}

test("the saved answer comes under the Mac key, and anything else is refused", () => {
  expect(parseSaved({})).toEqual({ acceptsWarnings: null });
  expect(parseSaved({ aceitaAvisos: true, eloComMac: false })).toEqual({ acceptsWarnings: true });
  expect(parseSaved({ aceitaAvisos: false })).toEqual({ acceptsWarnings: false });
  expect(parseSaved({ aceitaAvisos: "sim" })).toBeNull();
  expect(parseSaved([])).toBeNull();
  expect(parseSaved(null)).toBeNull();
});

test("the groups follow the Mac's order, with the connection named after the other computer", () => {
  expect(settingsGroups(windows, read(null)).map((group) => group.title)).toEqual([
    "Sessões",
    "Ponte",
    "Nunca sai daqui",
    "Pastas dos projetos",
    "Conexão com o Mac",
    "No terminal",
    "Log",
  ]);
  expect(settingsGroups(mac, read(null)).find((group) => group.id === "connection")?.title).toBe(
    "Conexão com o Windows",
  );
});

test("what belongs to the Mac only says so, with no switch and no made-up data", () => {
  for (const id of ["ponte", "stay-here", "project-folders"]) {
    const group = settingsGroups(windows, read(true)).find((item) => item.id === id);
    expect(group?.says).toBe(texts.onMac);
    expect(group?.rows).toEqual([]);
  }
  expect(page(read(true)).match(/role="switch"/g)?.length).toBe(1);
});

test("the switch shows what is saved and turns on only when it can be saved", () => {
  expect(page({ state: "reading" })).toContain("Lendo os ajustes…");
  expect(page({ state: "reading" })).toMatch(/role="switch" aria-checked="false"[^>]*disabled/);
  expect(page(read(true))).toMatch(/role="switch" aria-checked="true"/);
  expect(page(read(true))).not.toMatch(/role="switch"[^>]*disabled/);
  expect(page(read(false))).toMatch(/role="switch" aria-checked="false"/);
  expect(page(read(true, { saving: true }))).toMatch(/role="switch"[^>]*disabled/);
});

test("before the first answer, the row says the Bridge asks each time", () => {
  expect(page(read(null))).toContain(texts.notAnswered);
  expect(page(read(false))).not.toContain(texts.notAnswered);
});

test("a problem reading or saving is said in the row", () => {
  const unreadable = page({
    state: "unreadable",
    problem: "Não consegui ler os ajustes: acesso negado",
  });
  expect(unreadable).toContain("Não consegui ler os ajustes: acesso negado");
  expect(unreadable).toMatch(/role="switch"[^>]*disabled/);
  expect(page(read(false, { problem: "Não consegui gravar os ajustes: disco cheio" }))).toContain(
    "Não consegui gravar os ajustes: disco cheio",
  );
});

test("Saiba mais opens the same explanation as the first opening", () => {
  expect(page(read(null))).toContain('aria-expanded="false"');
  expect(page(read(null))).not.toContain(texts.question);
  const open = page(read(null), windows, true);
  expect(open).toContain(texts.question);
  for (const paragraph of texts.explanation) expect(plain(open)).toContain(paragraph);
});

test("the terminal commands are shown as code, and the Windows side has no ssh line", () => {
  const html = page(read(true));
  expect(html).toContain('<code class="mono">claude agents</code>');
  expect(html).toContain('<code class="mono">claude --resume</code>');
  expect(plain(html)).not.toContain("ssh");
  expect(html).toContain(texts.noLog);
  expect(html).toContain("Como a Bridge trabalha neste Windows.");
});

test("the tab starts reading, before the core answers", () => {
  const never = new Promise<never>(() => {});
  const html = renderToStaticMarkup(
    <SettingsTab here={windows} source={{ read: () => never, setAcceptsWarnings: () => never }} />,
  );
  expect(html).toContain("Lendo os ajustes…");
});

test("with no answer saved, the app asks first; with any answer, it doesn't", () => {
  expect(firstAsk({ acceptsWarnings: null })).toEqual({
    state: "asking",
    saving: false,
    problem: null,
  });
  expect(firstAsk({ acceptsWarnings: true })).toEqual({ state: "answered" });
  expect(firstAsk({ acceptsWarnings: false })).toEqual({ state: "answered" });
});

test("the first question explains both warnings and has two answers, neither the Enter default", () => {
  const html = renderToStaticMarkup(
    <FirstQuestion saving={false} problem={null} onAnswer={() => {}} />,
  );
  expect(html).toContain(texts.question);
  for (const paragraph of texts.explanation) expect(plain(html)).toContain(paragraph);
  expect(html).toContain(texts.changeLater);
  const buttons = [...html.matchAll(/<button([^>]*)>([^<]+)<\/button>/g)];
  expect(buttons.map((match) => match[2])).toEqual([firstAnswers.no, firstAnswers.yes]);
  for (const [, attributes] of buttons) {
    expect(attributes).toContain('type="button"');
    expect(attributes).not.toContain("autofocus");
    expect(attributes).not.toContain("primary");
  }
  expect(html).not.toContain("<form");
});

test("while the answer is saved the buttons wait, and a failure is said on the card", () => {
  const saving = renderToStaticMarkup(<FirstQuestion saving problem={null} onAnswer={() => {}} />);
  expect(saving.match(/disabled=""/g)?.length).toBe(2);
  const failed = renderToStaticMarkup(
    <FirstQuestion
      saving={false}
      problem="Não consegui gravar os ajustes: disco cheio"
      onAnswer={() => {}}
    />,
  );
  expect(failed).toContain('<p class="problem">Não consegui gravar os ajustes: disco cheio</p>');
});

test("the question sits over every tab, and the rest of the window waits for it", () => {
  const html = renderToStaticMarkup(
    <Shell
      here={windows}
      over={<FirstQuestion saving={false} problem={null} onAnswer={() => {}} />}
    />,
  );
  expect(html).toContain('role="dialog"');
  expect(html).toMatch(/<div class="frame" inert="">/);
  expect(html).toContain(texts.question);
});
