import { invoke } from "@tauri-apps/api/core";
import { computerName } from "../computer.ts";
import { hereComputer, type Here } from "../here.ts";
import { seenLine, type MacSettings, type MacView } from "../mac/macView.ts";
import { other } from "../shell/places.ts";
import { settingsFolders, settingsPage, settingsWindows } from "../words/settings.ts";
import { acceptsAlone } from "../words/opening.ts";
import { profilePage } from "../words/profile.ts";
import { tabs } from "../words/shared.ts";

export type Saved = { acceptsWarnings: boolean | null; opensWithWindows: boolean | null };

export type SettingsView =
  | { state: "reading" }
  | {
      state: "read";
      saved: Saved;
      saving: boolean;
      problem: string | null;
      failed?: "accepts" | "opens";
    }
  | { state: "unreadable"; problem: string };

export type LogView =
  | { state: "reading" }
  | { state: "none" }
  | { state: "known"; folder: string; opening: boolean; problem: string | null };

export type Row = {
  name: string;
  says: string[];
  on?: boolean;
  enabled?: boolean;
  more?: boolean;
  toggles?: "accepts" | "opens";
  mono?: boolean;
  action?: { label: string; enabled: boolean };
};

export type Seen = { text: string; stale: boolean };

export type Group = { id: string; title: string; says: string; rows: Row[]; seen?: Seen };

export const explanation = (): string[] => [
  acceptsAlone.twoQuestions(),
  acceptsAlone.newFolder(),
  acceptsAlone.bypass(),
  acceptsAlone.choice(),
];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseSaved(value: unknown): Saved | null {
  if (!isRecord(value)) return null;
  const opens = value["abreComWindows"] ?? null;
  if (opens !== null && typeof opens !== "boolean") return null;
  const accepts = value["aceitaAvisos"] ?? null;
  if (accepts !== null && typeof accepts !== "boolean") return null;
  return { acceptsWarnings: accepts, opensWithWindows: opens };
}

export type SettingsSource = {
  read: () => Promise<Saved>;
  setAcceptsWarnings: (on: boolean) => Promise<Saved>;
  setOpensWithWindows: (on: boolean) => Promise<Saved>;
  logFolder: () => Promise<string | null>;
  openLog: () => Promise<void>;
};

function said(error: unknown): string {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : settingsPage.noText();
}

async function checked(answer: Promise<unknown>): Promise<Saved> {
  let value: unknown;
  try {
    value = await answer;
  } catch (error) {
    throw new Error(said(error), { cause: error });
  }
  const saved = parseSaved(value);
  if (!saved) throw new Error(settingsPage.strange());
  return saved;
}

async function saidOr<T>(answer: Promise<T>): Promise<T> {
  try {
    return await answer;
  } catch (error) {
    throw new Error(said(error), { cause: error });
  }
}

export const coreSettings: SettingsSource = {
  read: () => checked(invoke("read_settings")),
  setAcceptsWarnings: (on) => checked(invoke("set_accepts_warnings", { on })),
  setOpensWithWindows: (on) => checked(invoke("set_opens_with_windows", { on })),
  logFolder: async () => {
    const folder: unknown = await saidOr(invoke("log_folder"));
    return typeof folder === "string" && folder !== "" ? folder : null;
  },
  openLog: async () => {
    await saidOr(invoke("open_log"));
  },
};

export function problemOf(error: unknown): string {
  return said(error);
}

function sessionsRow(view: SettingsView): Row {
  switch (view.state) {
    case "reading":
      return {
        name: settingsPage.accept(),
        says: [settingsWindows.reading()],
        on: false,
        enabled: false,
      };
    case "unreadable":
      return {
        name: settingsPage.accept(),
        says: [settingsPage.acceptSays(), view.problem],
        on: false,
        enabled: false,
        more: true,
      };
    case "read": {
      const says: string[] = [settingsPage.acceptSays()];
      if (view.saved.acceptsWarnings === null) says.push(settingsWindows.notAnswered());
      if (view.problem && view.failed !== "opens") says.push(view.problem);
      return {
        name: settingsPage.accept(),
        says,
        on: view.saved.acceptsWarnings === true,
        enabled: !view.saving,
        more: true,
      };
    }
  }
}

function opensRow(view: SettingsView): Row {
  if (view.state !== "read") {
    return {
      name: settingsWindows.open(),
      says: [settingsWindows.openSays()],
      on: false,
      enabled: false,
    };
  }
  const on = view.saved.opensWithWindows === true;
  const says: string[] = [settingsWindows.openSays()];
  if (!on) says.push(settingsWindows.openOff());
  if (view.problem && view.failed === "opens") says.push(view.problem);
  return { name: settingsWindows.open(), says, on, enabled: !view.saving, toggles: "opens" };
}

function logRow(log: LogView): Row {
  switch (log.state) {
    case "reading":
      return { name: settingsPage.log(), says: [settingsWindows.reading()] };
    case "none":
      return { name: settingsPage.log(), says: [settingsWindows.noLog()] };
    case "known":
      return {
        name: log.folder,
        says: log.problem ? [log.problem] : [],
        mono: true,
        action: { label: profilePage.openLog(), enabled: !log.opening },
      };
  }
}

export function pageLine(here: Here): string {
  const computer = hereComputer(here);
  if (computer === null) return settingsPage.works();
  return computer === "mac" ? settingsPage.worksOnMac() : settingsPage.worksOnWindows();
}

function fromMac(mac: MacView | null | undefined): { settings: MacSettings; seen: Seen } | null {
  if (!mac || mac.link === "notLinked" || !mac.settings) return null;
  return {
    settings: mac.settings,
    seen: {
      text: [settingsWindows.changesOnMac(), seenLine(mac)].filter((part) => part).join(" · "),
      stale: mac.link === "stale",
    },
  };
}

function macSays(id: string): string {
  switch (id) {
    case "ponte":
      return settingsWindows.movesSays();
    case "stay-here":
      return settingsFolders.stayHereSays();
    default:
      return settingsWindows.macProjectsSay();
  }
}

function macRows(id: string, settings: MacSettings): Row[] {
  switch (id) {
    case "ponte":
      return [
        {
          name: settingsWindows.moves(),
          says: [settings.liveCrossing ? settingsWindows.movesOn() : settingsWindows.movesOff()],
        },
      ];
    case "stay-here":
      if (settings.stayHere === null)
        return [{ name: settingsWindows.list(), says: [settingsWindows.stayHereUnread()] }];
      if (settings.stayHere.length === 0) return [{ name: settingsWindows.noStayHere(), says: [] }];
      return settings.stayHere.map((folder) => ({ name: folder, says: [] }));
    default:
      return [
        ...(settings.defaultFolder === null
          ? []
          : [{ name: settingsWindows.macStandard(), says: [settings.defaultFolder] }]),
        ...(settings.projectFolders.length === 0
          ? [{ name: settingsWindows.noMacProjects(), says: [] }]
          : settings.projectFolders.map(({ project, folder }) => ({
              name: project,
              says: [folder],
            }))),
      ];
  }
}

export function settingsGroups(
  here: Here,
  view: SettingsView,
  log: LogView,
  mac: MacView | null = null,
  answersOthers = false,
): Group[] {
  const there = computerName(other(hereComputer(here) ?? "windows"));
  const read = hereComputer(here) === "windows" ? fromMac(mac) : null;
  const onMac = (id: string, title: string): Group =>
    read
      ? { id, title, says: macSays(id), rows: macRows(id, read.settings), seen: read.seen }
      : { id, title, says: settingsWindows.onMac(), rows: [] };
  const thisWindows: Group[] =
    there === "Mac"
      ? [
          {
            id: "this-windows",
            title: settingsWindows.here(),
            says: settingsWindows.hereSays(),
            rows: [
              opensRow(view),
              ...(answersOthers ? [{ name: settingsPage.leavesOthers(), says: [] }] : []),
            ],
          },
        ]
      : [];
  return [
    ...thisWindows,
    {
      id: "sessions",
      title: tabs.agents(),
      says: settingsWindows.agentsSays(),
      rows: [sessionsRow(view)],
    },
    onMac("ponte", tabs.ponte()),
    onMac("stay-here", settingsFolders.stayHere()),
    ...(there === "Mac"
      ? [
          {
            id: "projects-here",
            title: settingsFolders.projects(),
            says: settingsFolders.projectsWindows(),
            rows: [],
          },
        ]
      : []),
    ...(there === "Mac" && !read
      ? []
      : [
          onMac(
            "project-folders",
            there === "Mac" ? settingsWindows.macProjects() : settingsFolders.projects(),
          ),
        ]),
    {
      id: "connection",
      title: there === "Mac" ? settingsPage.connectionMac() : settingsPage.connection(),
      says: there === "Mac" ? settingsWindows.macOpens() : settingsWindows.onMac(),
      rows: [],
    },
    { id: "terminal", title: settingsPage.terminal(), says: settingsPage.terminalSays(), rows: [] },
    { id: "log", title: settingsPage.log(), says: settingsPage.logSays(), rows: [logRow(log)] },
  ];
}

export function codeParts(text: string): { text: string; code: boolean }[] {
  return text
    .split("`")
    .map((part, index) => ({ text: part, code: index % 2 === 1 }))
    .filter((part) => part.text !== "");
}

export type FirstAsk =
  | { state: "checking" }
  | { state: "asking"; saving: boolean; problem: string | null }
  | { state: "answered" };

export function firstAsk(saved: Saved): FirstAsk {
  return saved.acceptsWarnings === null
    ? { state: "asking", saving: false, problem: null }
    : { state: "answered" };
}
