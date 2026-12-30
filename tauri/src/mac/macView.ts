import { invoke } from "@tauri-apps/api/core";
import { answerKey, changeWatcher, failedKey } from "../changes.ts";
import { useEffect, useState } from "react";
import { parseLine, type AgentLine } from "../agents.ts";
import { roles, type Mood, type Role } from "../characters/characters.ts";
import { documentPage, lookWhileShown, type Page } from "../shell/looking.ts";
import { useRefresh } from "../shell/refresh.ts";
import type { Agent } from "../shell/places.ts";

export const notLinked =
  "Os agentes do Mac aparecem aqui quando as duas Bridges estiverem ligadas.";

export type Link = "notLinked" | "live" | "stale";

export type MacStatus = {
  onPower: boolean | null;
  lidOpen: boolean | null;
  parkWaitSeconds: number | null;
  availableBytes: number | null;
};

export type MacAgent = {
  session: string | null;
  name: string;
  role: Role | null;
  project: string;
  task: string | null;
  mood: Mood;
};

export type MacCardAgent = MacAgent & {
  under: string;
  inTerminal: boolean;
  comes: boolean;
};

export type ProjectFolder = { project: string; folder: string };

export type WindowsHello = { registered: boolean; sha256: string | null };

export type MacSettings = {
  liveCrossing: boolean;
  stayHere: string[] | null;
  projectFolders: ProjectFolder[];
  defaultFolder: string | null;
  windowsHello: WindowsHello | null;
};

export type BuildLine = {
  request: string;
  repo: string;
  commit: string;
  command: string;
  from: string;
  channel: string;
  task: string | null;
  waits: string;
  run: string | null;
  branch: string | null;
  subject: string | null;
  asked: string | null;
};
export type MacStart = { id: string; name: string; shortcut: string; channelsRole: string | null };

export type StuckCard = {
  session: string;
  title: string;
  reached: string;
  since: string;
  note: string;
};

export type MacView = {
  link: Link;
  seen: string | null;
  problem: string | null;
  noAnswer: boolean;
  status: MacStatus | null;
  background: AgentLine[];
  inTerminal: AgentLine[];
  agents: MacAgent[];
  card: MacCardAgent[];
  settings: MacSettings | null;
  builds: BuildLine[] | null;
  starts: MacStart[];
  stuck: StuckCard[];
  computer?: string | null;
};

export const unlinked: MacView = {
  link: "notLinked",
  seen: null,
  problem: null,
  noAnswer: false,
  status: null,
  background: [],
  inTerminal: [],
  agents: [],
  card: [],
  settings: null,
  builds: null,
  starts: [],
  stuck: [],
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function optionalText(value: unknown): string | null | undefined {
  if (value === null || value === undefined) return null;
  return typeof value === "string" ? value : undefined;
}

function optionalFlag(value: unknown): boolean | null | undefined {
  if (value === null || value === undefined) return null;
  return typeof value === "boolean" ? value : undefined;
}

function optionalSeconds(value: unknown): number | null | undefined {
  if (value === null || value === undefined) return null;
  return typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : undefined;
}

function parseLink(value: unknown): Link | null {
  return value === "notLinked" || value === "live" || value === "stale" ? value : null;
}

function parseMood(value: unknown): Mood | null {
  return value === "working" || value === "needsYou" || value === "resting" ? value : null;
}

function parseRole(value: unknown): Role | null | undefined {
  if (value === null || value === undefined) return null;
  return roles.find((role) => role === value) ?? undefined;
}

function parseStatus(value: unknown): MacStatus | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isRecord(value)) return undefined;
  const onPower = optionalFlag(value["onPower"]);
  const lidOpen = optionalFlag(value["lidOpen"]);
  const parkWaitSeconds = optionalSeconds(value["parkWaitSeconds"]);
  const availableBytes = optionalSeconds(value["availableBytes"]);
  if (
    onPower === undefined ||
    lidOpen === undefined ||
    parkWaitSeconds === undefined ||
    availableBytes === undefined
  ) {
    return undefined;
  }
  return { onPower, lidOpen, parkWaitSeconds, availableBytes };
}

function parseAgent(value: unknown): MacAgent | null {
  if (!isRecord(value)) return null;
  const { name, project } = value;
  const session = optionalText(value["session"]);
  const role = parseRole(value["role"]);
  const task = optionalText(value["task"]);
  const mood = parseMood(value["mood"]);
  if (typeof name !== "string" || typeof project !== "string") return null;
  if (session === undefined || role === undefined || task === undefined || mood === null)
    return null;
  return { session, name, role, project, task, mood };
}

function parseCardAgent(value: unknown): MacCardAgent | null {
  const agent = parseAgent(value);
  if (agent === null || !isRecord(value)) return null;
  const { under, inTerminal, comes } = value;
  if (typeof under !== "string" || typeof inTerminal !== "boolean" || typeof comes !== "boolean")
    return null;
  return { ...agent, under, inTerminal, comes };
}

function texts(value: unknown): string[] | null {
  if (!Array.isArray(value)) return null;
  return value.every((item) => typeof item === "string") ? value : null;
}

function parseFolder(value: unknown): ProjectFolder | null {
  if (!isRecord(value)) return null;
  const { project, folder } = value;
  return typeof project === "string" && typeof folder === "string" ? { project, folder } : null;
}

function parseStayHere(value: unknown): string[] | null | undefined {
  if (value === null || value === undefined) return null;
  return texts(value) ?? undefined;
}

function parseWindowsHello(value: unknown): WindowsHello | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isRecord(value)) return undefined;
  const { registered, sha256 } = value;
  if (typeof registered !== "boolean") return undefined;
  if (sha256 === null || sha256 === undefined) return { registered, sha256: null };
  if (typeof sha256 !== "string" || !/^[0-9a-f]{64}$/.test(sha256)) return undefined;
  return { registered, sha256 };
}

function parseSettings(value: unknown): MacSettings | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isRecord(value)) return undefined;
  const { liveCrossing } = value;
  const defaultFolder = value["defaultFolder"] ?? null;
  const stayHere = parseStayHere(value["stayHere"]);
  const projectFolders = all(value["projectFolders"], parseFolder);
  const windowsHello = parseWindowsHello(value["windowsHello"]);
  if (
    typeof liveCrossing !== "boolean" ||
    stayHere === undefined ||
    projectFolders === null ||
    (defaultFolder !== null && typeof defaultFolder !== "string") ||
    windowsHello === undefined
  )
    return undefined;
  return { liveCrossing, stayHere, projectFolders, defaultFolder, windowsHello };
}

function parseBuild(value: unknown): BuildLine | null {
  if (!isRecord(value)) return null;
  const { request, repo, commit, command, from, channel, waits } = value;
  const task = optionalText(value["task"]);
  const run = optionalText(value["run"]);
  const branch = optionalText(value["branch"]);
  const subject = optionalText(value["subject"]);
  const asked = optionalText(value["asked"]);
  const words = [request, repo, commit, command, from, channel, waits];
  const maybe = [task, run, branch, subject, asked];
  if (maybe.includes(undefined) || !words.every((word) => typeof word === "string")) return null;
  return {
    request: String(request),
    repo: String(repo),
    commit: String(commit),
    command: String(command),
    from: String(from),
    channel: String(channel),
    task: task ?? null,
    waits: String(waits),
    run: run ?? null,
    branch: branch ?? null,
    subject: subject ?? null,
    asked: asked ?? null,
  };
}

function parseBuilds(value: unknown): BuildLine[] | null | undefined {
  if (value === null || value === undefined) return null;
  return all(value, parseBuild) ?? undefined;
}

function parseStart(value: unknown): MacStart | null {
  if (!isRecord(value)) return null;
  const { id, name, shortcut } = value;
  const channelsRole = optionalText(value["channelsRole"]);
  if (typeof id !== "string" || typeof name !== "string" || typeof shortcut !== "string")
    return null;
  if (channelsRole === undefined) return null;
  return { id, name, shortcut, channelsRole };
}

function parseStuck(value: unknown): StuckCard | null {
  if (!isRecord(value)) return null;
  const { session, title, reached, since, note } = value;
  if (typeof session !== "string" || typeof title !== "string" || typeof reached !== "string")
    return null;
  if (typeof since !== "string" || typeof note !== "string") return null;
  return { session, title, reached, since, note };
}

function all<T>(value: unknown, parse: (item: unknown) => T | null): T[] | null {
  if (!Array.isArray(value)) return null;
  const parsed = value.map(parse);
  return parsed.every((item) => item !== null) ? parsed.filter((item) => item !== null) : null;
}

export function parseMacView(value: unknown): MacView | null {
  if (!isRecord(value)) return null;
  const link = parseLink(value["link"]);
  const seen = optionalText(value["seen"]);
  const problem = optionalText(value["problem"]);
  const noAnswer = value["noAnswer"];
  const status = parseStatus(value["status"]);
  const background = all(value["background"], parseLine);
  const inTerminal = all(value["inTerminal"], parseLine);
  const agents = all(value["agents"], parseAgent);
  const card = all(value["card"], parseCardAgent);
  const settings = parseSettings(value["settings"]);
  const builds = parseBuilds(value["builds"]);
  const starts = all(value["starts"], parseStart);
  const stuck = all(value["stuck"], parseStuck);
  if (link === null || seen === undefined || problem === undefined || status === undefined)
    return null;
  if (background === null || inTerminal === null || agents === null || settings === undefined)
    return null;
  if (builds === undefined || starts === null || stuck === null || card === null) return null;
  if (typeof noAnswer !== "boolean") return null;
  return {
    link,
    seen,
    problem,
    noAnswer,
    status,
    background,
    inTerminal,
    agents,
    card,
    settings,
    builds,
    starts,
    stuck,
    ...("computer" in value
      ? { computer: typeof value["computer"] === "string" ? value["computer"] : null }
      : {}),
  };
}

export function statusWords(status: MacStatus | null): string[] {
  if (!status) return [];
  const words: string[] = [];
  if (status.onPower !== null) words.push(status.onPower ? "na tomada" : "na bateria");
  if (status.lidOpen !== null) words.push(status.lidOpen ? "tampa aberta" : "tampa fechada");
  return words;
}

export function seenLine(view: MacView): string | null {
  if (view.link === "notLinked") return view.problem ?? notLinked;
  const seen = view.seen ? `visto ${view.seen}` : null;
  if (view.link === "live") return seen;
  return [seen, view.problem].filter((part) => part !== null).join(" · ");
}

function cardAgent({
  session,
  name,
  role,
  project,
  task,
  mood,
  under,
  inTerminal,
}: MacCardAgent): Agent {
  return { session, name, role, project, task, under, mood, inTerminal };
}

export function placeAgents(view: MacView): Agent[] {
  return view.card.map(cardAgent);
}

export function comingAgents(view: MacView): Agent[] {
  return view.card.filter((agent) => agent.comes).map(cardAgent);
}

const gigabyte = 1_073_741_824;

const oneDecimal = new Intl.NumberFormat("pt-BR", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});

export function freeMemory(status: MacStatus | null): string | null {
  if (status?.availableBytes === null || status?.availableBytes === undefined) return null;
  return `${oneDecimal.format(status.availableBytes / gigabyte)} GB livres`;
}

export type MacSource = () => Promise<unknown>;

export const coreMac: MacSource = () => invoke("mac_view");

export const coreMacNow: MacSource = () => invoke("look_at_mac");

const unknownAnswer = "O núcleo respondeu num formato que a tela não conhece.";

export function useMacView(
  source: MacSource = coreMac,
  every = 5_000,
  page: Page = documentPage,
  now: MacSource = coreMacNow,
): MacView | null {
  const [view, setView] = useState<MacView | null>(null);
  const refresh = useRefresh();
  useEffect(() => {
    let alive = true;
    const changed = changeWatcher();
    const look = (from: MacSource) =>
      from().then(
        (answer) => {
          if (alive && changed(answerKey(answer)))
            setView(parseMacView(answer) ?? { ...unlinked, problem: unknownAnswer });
        },
        () => {
          if (alive && changed(failedKey)) setView(unlinked);
        },
      );
    const stop = lookWhileShown(() => void look(source), page, every);
    const leave = refresh.join(() => look(now));
    return () => {
      alive = false;
      stop();
      leave();
    };
  }, [source, every, page, now, refresh]);
  return view;
}
