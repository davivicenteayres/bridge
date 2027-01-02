import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Here } from "../here.ts";
import { settingsGroups, type SettingsView } from "../settings/settings.ts";
import { SettingsScreen } from "../tabs/SettingsTab.tsx";
import { parseMacView, unlinked, type MacView } from "./macView.ts";
import { settingsFolders, settingsWindows } from "../words/settings.ts";

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };
const read: SettingsView = {
  state: "read",
  saved: { acceptsWarnings: true, opensWithWindows: null },
  saving: false,
  problem: null,
};
const macOnly = ["ponte", "stay-here", "project-folders"];

const settings = {
  windowsHello: null,
  defaultFolder: null,
  liveCrossing: true,
  stayHere: ["private-notes", "taxes"],
  projectFolders: [
    { project: "side-project", folder: "side-project" },
    { project: "work/web-server", folder: "web-server" },
  ],
};

const live: MacView = { ...unlinked, link: "live", seen: "agora", settings };
const stale: MacView = {
  ...live,
  link: "stale",
  seen: "há 3 min",
  problem: "O elo com o Mac caiu.",
};

const group = (id: string, view: MacView | null, here: Here = windows) =>
  settingsGroups(here, read, { state: "none" }, view).find((item) => item.id === id);

const plain = (html: string) => html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

test("the Mac settings from the core are read, and a wrong shape is refused", () => {
  const core = {
    link: "live",
    seen: "agora",
    problem: null,
    noAnswer: false,
    status: null,
    background: [],
    inTerminal: [],
    agents: [],
    card: [],
    starts: [],
    stuck: [],
  };
  expect(parseMacView({ ...core, settings })?.settings).toEqual(settings);
  expect(parseMacView({ ...core, settings: { ...settings, stayHere: null } })?.settings).toEqual({
    ...settings,
    stayHere: null,
  });
  expect(parseMacView({ ...core, settings: null })?.settings).toBeNull();
  const hello = (windowsHello: unknown) =>
    parseMacView({ ...core, settings: { ...settings, windowsHello } })?.settings?.windowsHello;
  const digest = "ab".repeat(32);
  expect(hello(undefined)).toBeNull();
  expect(hello({ registered: false })).toEqual({ registered: false, sha256: null });
  expect(hello({ registered: true, sha256: digest })).toEqual({ registered: true, sha256: digest });
  expect(hello({ registered: true, sha256: "AB".repeat(32) })).toBeUndefined();
  expect(hello({ registered: "yes" })).toBeUndefined();
  expect(parseMacView({ ...core, settings: { ...settings, stayHere: [1] } })).toBeNull();
  expect(
    parseMacView({ ...core, settings: { ...settings, windowsHello: null, liveCrossing: "yes" } }),
  ).toBeNull();
  expect(
    parseMacView({ ...core, settings: { ...settings, projectFolders: [{ project: "x" }] } }),
  ).toBeNull();
});

test("on the Windows, the three Mac groups show the Mac's values and say they change on the Mac", () => {
  expect(macOnly.map((id) => group(id, live)?.says)).toEqual([
    settingsWindows.movesSays(),
    settingsFolders.stayHereSays(),
    settingsWindows.macProjectsSay(),
  ]);
  for (const id of macOnly) {
    expect(group(id, live)?.seen).toEqual({ text: "Muda no Mac · visto agora", stale: false });
  }
  expect(group("ponte", live)?.rows).toEqual([
    { name: "Ponte ao vivo", says: [settingsWindows.movesOn()] },
  ]);
  expect(group("stay-here", live)?.rows.map((row) => row.name)).toEqual(["private-notes", "taxes"]);
  expect(group("project-folders", live)?.rows).toEqual([
    { name: "side-project", says: ["side-project"] },
    { name: "work/web-server", says: ["web-server"] },
  ]);
});

test("the group sentences hold when read on the Windows", () => {
  for (const sentence of [
    settingsWindows.movesSays(),
    settingsFolders.stayHereSays(),
    settingsWindows.macProjectsSay(),
  ]) {
    expect(sentence).not.toContain("pro Windows");
    expect(sentence).not.toContain("pra cá");
    expect(sentence).not.toContain("neste Mac");
  }
});

test("the Mac values never come with a switch", () => {
  const html = renderToStaticMarkup(
    <SettingsScreen
      here={windows}
      view={read}
      log={{ state: "none" }}
      onAccepts={() => {}}
      onOpens={() => {}}
      onOpenLog={() => {}}
      mac={live}
    />,
  );
  expect(html.match(/role="switch"/g)?.length).toBe(2);
  expect(plain(html)).toContain("Ponte ao vivo");
  expect(plain(html)).toContain("private-notes");
  const stayHere = html.slice(html.indexOf('aria-label="Nunca sai daqui"'));
  const order = [
    "Nunca sai daqui",
    "Muda no Mac · visto agora",
    settingsFolders.stayHereSays(),
    "private-notes",
  ].map((text) => plain(stayHere).indexOf(text));
  expect(order.every((at) => at >= 0)).toBe(true);
  expect(order.toSorted((a, b) => a - b)).toEqual(order);
  expect(plain(html).match(/Muda no Mac/g)?.length).toBe(3);
});

test("an old reading is marked on each group, never shown as now", () => {
  expect(group("ponte", stale)?.seen).toEqual({
    text: "Muda no Mac · visto há 3 min · O elo com o Mac caiu.",
    stale: true,
  });
  const html = renderToStaticMarkup(
    <SettingsScreen
      here={windows}
      view={read}
      log={{ state: "none" }}
      onAccepts={() => {}}
      onOpens={() => {}}
      onOpenLog={() => {}}
      mac={stale}
    />,
  );
  expect(html.match(/class="session-notice problem"/g)?.length).toBe(3);
  expect(plain(html)).not.toContain("visto agora");
});

test("empty lists, an unreadable list and the bridge switched off are said in words", () => {
  const off: MacView = {
    ...live,
    settings: {
      windowsHello: null,
      defaultFolder: null,
      liveCrossing: false,
      stayHere: null,
      projectFolders: [],
    },
  };
  expect(group("ponte", off)?.rows[0]?.says).toEqual([settingsWindows.movesOff()]);
  expect(group("stay-here", off)?.rows).toEqual([
    { name: "Lista", says: [settingsWindows.stayHereUnread()] },
  ]);
  expect(group("project-folders", off)?.rows).toEqual([
    { name: settingsWindows.noMacProjects(), says: [] },
  ]);
  const none: MacView = { ...live, settings: { ...settings, stayHere: [] } };
  expect(group("stay-here", none)?.rows).toEqual([
    { name: settingsWindows.noStayHere(), says: [] },
  ]);
});

test("a Mac that does not announce its settings, or no link, keeps today's sentence", () => {
  const silent: MacView = { ...live, settings: null };
  for (const view of [silent, unlinked, null]) {
    expect(group("project-folders", view)).toBeUndefined();
    for (const id of ["ponte", "stay-here"]) {
      expect(group(id, view)?.says).toBe(settingsWindows.onMac());
      expect(group(id, view)?.rows).toEqual([]);
      expect(group(id, view)?.seen).toBeUndefined();
    }
  }
});

test("the Bridge on the Mac never shows the Mac view as if it came from the other side", () => {
  for (const id of macOnly) {
    expect(group(id, live, mac)?.says).toBe(settingsWindows.onMac());
    expect(group(id, live, mac)?.rows).toEqual([]);
  }
});
