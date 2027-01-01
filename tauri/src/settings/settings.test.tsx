import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import type { Here } from "../here.ts";
import { SettingsScreen, SettingsTab } from "../tabs/SettingsTab.tsx";
import { FirstQuestion } from "./FirstQuestion.tsx";
import {
  explanation,
  firstAsk,
  parseSaved,
  settingsGroups,
  type LogView,
  type SettingsView,
} from "./settings.ts";
import { settingsPage, settingsWindows } from "../words/settings.ts";
import { acceptsAlone } from "../words/opening.ts";

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };
const read = (
  accepts: boolean | null,
  extra: Partial<{ saving: boolean; problem: string }> = {},
): SettingsView => ({
  state: "read",
  saved: { acceptsWarnings: accepts, opensWithWindows: null },
  saving: extra.saving ?? false,
  problem: extra.problem ?? null,
});

const logAt = (
  folder: string,
  extra: Partial<{ opening: boolean; problem: string }> = {},
): LogView => ({
  state: "known",
  folder,
  opening: extra.opening ?? false,
  problem: extra.problem ?? null,
});
const windowsLog = logAt("%LOCALAPPDATA%\\Bridge\\Logs");

function page(
  view: SettingsView,
  here: Here = windows,
  startOpen = false,
  log: LogView = windowsLog,
): string {
  return renderToStaticMarkup(
    <SettingsScreen
      here={here}
      view={view}
      log={log}
      onAccepts={() => {}}
      onOpens={() => {}}
      onOpenLog={() => {}}
      startOpen={startOpen}
    />,
  );
}

function plain(html: string): string {
  return html.replace(/<[^>]+>/g, " ").replace(/&#x27;/g, "'");
}

test("the saved answer comes under the Mac key, and anything else is refused", () => {
  expect(parseSaved({})).toEqual({ acceptsWarnings: null, opensWithWindows: null });
  expect(parseSaved({ aceitaAvisos: true, eloComMac: false })).toEqual({
    acceptsWarnings: true,
    opensWithWindows: null,
  });
  expect(parseSaved({ aceitaAvisos: false })).toEqual({
    acceptsWarnings: false,
    opensWithWindows: null,
  });
  expect(parseSaved({ aceitaAvisos: "sim" })).toBeNull();
  expect(parseSaved([])).toBeNull();
  expect(parseSaved(null)).toBeNull();
});

test("the groups follow the Mac's order, with the connection named after the other computer", () => {
  expect(settingsGroups(windows, read(null), windowsLog).map((group) => group.title)).toEqual([
    "Neste Windows",
    "Agentes",
    "Ponte",
    "Nunca sai daqui",
    "Pastas dos projetos",
    "Conexão com o Mac",
    "No terminal",
    "Log",
  ]);
  expect(
    settingsGroups(mac, read(null), windowsLog).find((group) => group.id === "connection")?.title,
  ).toBe("Conexão com o Windows");
  expect(settingsGroups(mac, read(null), windowsLog).map((group) => group.id)).not.toContain(
    "this-windows",
  );
});

test("what is the Bridge's own on this Windows has its card on top, and the connection keeps only the Mac", () => {
  const groups = settingsGroups(windows, read(true), windowsLog);
  expect(groups[0]?.title).toBe("Neste Windows");
  expect(groups[0]?.says).toBe(settingsWindows.hereSays());
  expect(groups[0]?.rows.map((row) => row.name)).toEqual([settingsWindows.open()]);
  const connection = groups.find((group) => group.id === "connection");
  expect(connection?.says).toBe(settingsWindows.macOpens());
  expect(connection?.rows).toEqual([]);
  const html = page(read(true));
  const top = html.slice(html.indexOf("<h2>Neste Windows</h2>"), html.indexOf("<h2>Agentes</h2>"));
  expect(top).toContain(`aria-label="${settingsWindows.open()}"`);
  const link = html.slice(
    html.indexOf("<h2>Conexão com o Mac</h2>"),
    html.indexOf("<h2>No terminal</h2>"),
  );
  expect(link).not.toContain(settingsWindows.open());
  expect(link).not.toContain('role="switch"');
});

test("what belongs to the Mac only says so, with no switch and no made-up data", () => {
  const ids = settingsGroups(windows, read(true), windowsLog).map((group) => group.id);
  expect(ids).toContain("projects-here");
  expect(ids).not.toContain("project-folders");
  for (const id of ["ponte", "stay-here"]) {
    const group = settingsGroups(windows, read(true), windowsLog).find((item) => item.id === id);
    expect(group?.says).toBe(settingsWindows.onMac());
    expect(group?.rows).toEqual([]);
  }
  expect(page(read(true)).match(/role="switch"/g)?.length).toBe(2);
  expect(page(read(true), mac).match(/role="switch"/g)?.length).toBe(1);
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
  expect(page(read(null))).toContain(settingsWindows.notAnswered());
  expect(page(read(false))).not.toContain(settingsWindows.notAnswered());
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
  expect(page(read(null))).not.toContain(acceptsAlone.question());
  const open = page(read(null), windows, true);
  expect(open).toContain(acceptsAlone.question());
  for (const paragraph of explanation()) expect(plain(open)).toContain(paragraph);
});

test("the terminal commands are shown as code, and the Windows side has no ssh line", () => {
  const html = page(read(true));
  expect(html).toContain('<code class="mono">claude agents</code>');
  expect(html).toContain('<code class="mono">claude --resume</code>');
  expect(plain(html)).not.toContain("ssh");
  expect(html).toContain("Como a Bridge trabalha neste Windows.");
});

function opensRowOf(here: Here, view: SettingsView) {
  return settingsGroups(here, view, windowsLog)
    .find((group) => group.id === "this-windows")
    ?.rows.find((item) => item.name === settingsWindows.open());
}

test("opening with Windows is a switch on the Windows side only, off until someone turns it on", () => {
  expect(opensRowOf(mac, read(true))).toBeUndefined();
  const off = opensRowOf(windows, read(true));
  expect(off?.on).toBe(false);
  expect(off?.enabled).toBe(true);
  expect(off?.toggles).toBe("opens");
  expect(off?.says).toEqual([settingsWindows.openSays(), settingsWindows.openOff()]);
  const on = opensRowOf(windows, {
    state: "read",
    saved: { acceptsWarnings: true, opensWithWindows: true },
    saving: false,
    problem: null,
  });
  expect(on?.on).toBe(true);
  expect(on?.says).toEqual([settingsWindows.openSays()]);
  expect(opensRowOf(windows, { state: "reading" })?.enabled).toBe(false);
  expect(parseSaved({ abreComWindows: true })).toEqual({
    acceptsWarnings: null,
    opensWithWindows: true,
  });
  expect(parseSaved({ abreComWindows: "sim" })).toBeNull();
});

const firstRows = (answers: boolean) =>
  settingsGroups(windows, read(true), windowsLog, null, answers)[0]?.rows.map(({ name }) => name);

test("leaving is said to stop answering only when there are other computers", () => {
  expect(firstRows(false)).toEqual([settingsWindows.open()]);
  expect(firstRows(true)).toEqual([settingsWindows.open(), settingsPage.leavesOthers()]);
});

test("a switch that fails says so under itself, not under the other one", () => {
  const problem = "Não deu pra registrar a Bridge pra abrir com o Windows: acesso negado";
  const failed: SettingsView = {
    state: "read",
    saved: { acceptsWarnings: true, opensWithWindows: null },
    saving: false,
    problem,
    failed: "opens",
  };
  const groups = settingsGroups(windows, failed, windowsLog);
  const says = (id: string) => groups.find((group) => group.id === id)?.rows[0]?.says ?? [];
  expect(says("this-windows")).toContain(problem);
  expect(says("sessions")).not.toContain(problem);
  const other = settingsGroups(windows, read(true, { problem: "não gravou" }), windowsLog);
  expect(other.find((group) => group.id === "sessions")?.rows[0]?.says).toContain("não gravou");
  expect(other.find((group) => group.id === "this-windows")?.rows[0]?.says).not.toContain(
    "não gravou",
  );
});

test("the log card shows the folder and a button to open it", () => {
  const html = page(read(true));
  expect(html).toContain('<span class="mono">%LOCALAPPDATA%\\Bridge\\Logs</span>');
  expect(html).toMatch(/<button type="button" class="capsule">Abrir o log<\/button>/);
  expect(plain(html)).toContain(settingsPage.logSays());
  expect(html).not.toContain(settingsWindows.noLog());
});

test("while the folder opens the button waits, and a failure is said under the folder", () => {
  const opening = page(
    read(true),
    windows,
    false,
    logAt("~/Library/Logs/Bridge", { opening: true }),
  );
  expect(opening).toMatch(
    /<button type="button" class="capsule" disabled="">Abrir o log<\/button>/,
  );
  const failed = page(
    read(true),
    mac,
    false,
    logAt("~/Library/Logs/Bridge", { problem: "Não deu pra abrir a pasta do log: sem permissão" }),
  );
  expect(plain(failed)).toContain("Não deu pra abrir a pasta do log: sem permissão");
  expect(failed).not.toContain("disabled");
});

test("with nowhere to write the log, the card says so and has no button", () => {
  const html = page(read(true), windows, false, { state: "none" });
  expect(html).toContain(settingsWindows.noLog());
  expect(html).not.toContain("Abrir o log");
  const reading = page(read(true), windows, false, { state: "reading" });
  expect(reading).not.toContain("Abrir o log");
});

test("the tab starts reading, before the core answers", () => {
  const never = new Promise<never>(() => {});
  const html = renderToStaticMarkup(
    <SettingsTab
      here={windows}
      source={{
        read: () => never,
        setAcceptsWarnings: () => never,
        setOpensWithWindows: () => never,
        logFolder: () => never,
        openLog: () => never,
      }}
    />,
  );
  expect(html).toContain("Lendo os ajustes…");
});

test("with no answer saved, the app asks first; with any answer, it doesn't", () => {
  expect(firstAsk({ acceptsWarnings: null, opensWithWindows: null })).toEqual({
    state: "asking",
    saving: false,
    problem: null,
  });
  expect(firstAsk({ acceptsWarnings: true, opensWithWindows: null })).toEqual({
    state: "answered",
  });
  expect(firstAsk({ acceptsWarnings: false, opensWithWindows: null })).toEqual({
    state: "answered",
  });
});

test("the first question explains both warnings and has two answers, neither the Enter default", () => {
  const html = renderToStaticMarkup(
    <FirstQuestion saving={false} problem={null} onAnswer={() => {}} />,
  );
  expect(html).toContain(acceptsAlone.question());
  for (const paragraph of explanation()) expect(plain(html)).toContain(paragraph);
  expect(html).toContain(acceptsAlone.changeLater());
  const buttons = [...html.matchAll(/<button([^>]*)>([^<]+)<\/button>/g)];
  expect(buttons.map((match) => match[2])).toEqual([acceptsAlone.no(), acceptsAlone.yes()]);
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
  expect(html).toContain(acceptsAlone.question());
});
