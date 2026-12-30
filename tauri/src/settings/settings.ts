import { invoke } from "@tauri-apps/api/core";
import { computerName } from "../computer.ts";
import { hereComputer, type Here } from "../here.ts";
import { seenLine, type MacSettings, type MacView } from "../mac/macView.ts";
import { other } from "../shell/places.ts";
import { projectTexts } from "./projectFolders.ts";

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

export const texts = {
  sessions:
    "A Bridge responde sim por você quando o Claude Code pergunta se confia numa pasta nova ou mostra o aviso do ⚡.",
  notAnswered: "Você ainda não respondeu. Até lá, a Bridge pergunta a cada aviso.",
  reading: "Lendo os ajustes…",
  onMac: "Esse ajuste fica na Bridge do Mac.",
  changesOnMac: "Muda no Mac",
  macPonte:
    "Liga de verdade a travessia dos agentes entre o Mac e o Windows, pelos botões da Ponte nas duas Bridges.",
  macStayHere:
    "Os agentes dessas pastas, e das pastas dentro delas, não vão pra outro computador: nem os arquivos nem a conversa.",
  macProjectFolders:
    "Onde fica, no Mac, o repo de cada projeto do Windows. Sem pasta lá, o agente não vem.",
  liveOn: "Ligada no Mac: os agentes atravessam pela Ponte.",
  liveOff: "Desligada no Mac: nenhum agente atravessa pela Ponte.",
  noStayHere: "Nenhuma pasta marcada no Mac.",
  stayHereUnread:
    "O Mac não conseguiu ler essa lista. Enquanto isso, nenhum agente muda de computador.",
  macDefaultFolder: "Pasta padrão dos agentes no Mac",
  noProjectFolders: "Nenhum projeto com pasta escolhida no Mac.",
  thisWindows:
    "O que é da própria Bridge neste Windows, e não muda nada no Mac: quando ela abre e o fundo da janela.",
  macOpens: "Quem abre a conexão é o Mac: o elo liga nos Ajustes da Bridge de lá.",
  opensWithWindows:
    "A Bridge abre sozinha quando você entra no Windows e fica na bandeja, sem janela. É ela que o Mac procura pra ligar o elo.",
  opensOff:
    "Desligado, o Mac perde o elo quando o Windows reinicia, até você abrir a Bridge. Vale ligar.",
  leavesOthers: "Ao sair da Bridge, este computador deixa de responder aos outros.",
  terminal:
    "Os agentes em segundo plano também aparecem no `claude agents`, e uma conversa parada volta com `claude --resume`.",
  log: "O que a Bridge fez, comando a comando: cada passo da Ponte, os erros e por que ela fechou.",
  noLog: "A Bridge não achou onde gravar o log neste computador.",
  openLog: "Abrir o log",
  question: "A Bridge pode aceitar sozinha os avisos do Claude Code?",
  changeLater: "Dá pra trocar depois em Ajustes.",
  explanation: [
    "O Claude Code faz duas perguntas antes de abrir certos agentes em segundo plano, e a Bridge pode responder sim por você.",
    "Pasta nova: ele pergunta se você confia nela. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json).",
    "Preset com ⚡: na primeira vez em cada computador, ele mostra o aviso do modo sem confirmação. Aceitar vale pra todos os agentes ⚡ daquele computador: eles rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que esse modo é pra um ambiente isolado.",
    "Com o sim, a Bridge aceita os dois sozinha, no Mac e no Windows. Com o não, ela mostra um botão a cada vez, e você decide na hora.",
  ],
} as const;

export const acceptName = "Aceitar sozinha os avisos do Claude Code";
export const opensName = "Abrir com o Windows";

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
      : "erro sem texto";
}

async function checked(answer: Promise<unknown>): Promise<Saved> {
  let value: unknown;
  try {
    value = await answer;
  } catch (error) {
    throw new Error(said(error), { cause: error });
  }
  const saved = parseSaved(value);
  if (!saved) throw new Error("O núcleo mandou ajustes numa forma que a tela não conhece.");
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
      return { name: acceptName, says: [texts.reading], on: false, enabled: false };
    case "unreadable":
      return {
        name: acceptName,
        says: [texts.sessions, view.problem],
        on: false,
        enabled: false,
        more: true,
      };
    case "read": {
      const says: string[] = [texts.sessions];
      if (view.saved.acceptsWarnings === null) says.push(texts.notAnswered);
      if (view.problem && view.failed !== "opens") says.push(view.problem);
      return {
        name: acceptName,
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
    return { name: opensName, says: [texts.opensWithWindows], on: false, enabled: false };
  }
  const on = view.saved.opensWithWindows === true;
  const says: string[] = [texts.opensWithWindows];
  if (!on) says.push(texts.opensOff);
  if (view.problem && view.failed === "opens") says.push(view.problem);
  return { name: opensName, says, on, enabled: !view.saving, toggles: "opens" };
}

function logRow(log: LogView): Row {
  switch (log.state) {
    case "reading":
      return { name: "Log", says: [texts.reading] };
    case "none":
      return { name: "Log", says: [texts.noLog] };
    case "known":
      return {
        name: log.folder,
        says: log.problem ? [log.problem] : [],
        mono: true,
        action: { label: texts.openLog, enabled: !log.opening },
      };
  }
}

export function pageLine(here: Here): string {
  const computer = hereComputer(here);
  return computer
    ? `Como a Bridge trabalha neste ${computerName(computer)}.`
    : "Como a Bridge trabalha.";
}

function fromMac(mac: MacView | null | undefined): { settings: MacSettings; seen: Seen } | null {
  if (!mac || mac.link === "notLinked" || !mac.settings) return null;
  return {
    settings: mac.settings,
    seen: {
      text: [texts.changesOnMac, seenLine(mac)].filter((part) => part).join(" · "),
      stale: mac.link === "stale",
    },
  };
}

function macSays(id: string): string {
  switch (id) {
    case "ponte":
      return texts.macPonte;
    case "stay-here":
      return texts.macStayHere;
    default:
      return texts.macProjectFolders;
  }
}

function macRows(id: string, settings: MacSettings): Row[] {
  switch (id) {
    case "ponte":
      return [
        { name: "Ponte ao vivo", says: [settings.liveCrossing ? texts.liveOn : texts.liveOff] },
      ];
    case "stay-here":
      if (settings.stayHere === null) return [{ name: "Lista", says: [texts.stayHereUnread] }];
      if (settings.stayHere.length === 0) return [{ name: texts.noStayHere, says: [] }];
      return settings.stayHere.map((folder) => ({ name: folder, says: [] }));
    default:
      return [
        ...(settings.defaultFolder === null
          ? []
          : [{ name: texts.macDefaultFolder, says: [settings.defaultFolder] }]),
        ...(settings.projectFolders.length === 0
          ? [{ name: texts.noProjectFolders, says: [] }]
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
      : { id, title, says: texts.onMac, rows: [] };
  const thisWindows: Group[] =
    there === "Mac"
      ? [
          {
            id: "this-windows",
            title: "Neste Windows",
            says: texts.thisWindows,
            rows: [
              opensRow(view),
              ...(answersOthers ? [{ name: texts.leavesOthers, says: [] }] : []),
            ],
          },
        ]
      : [];
  return [
    ...thisWindows,
    {
      id: "sessions",
      title: "Agentes",
      says: "O que a Bridge faz quando abre um agente do Claude Code.",
      rows: [sessionsRow(view)],
    },
    onMac("ponte", "Ponte"),
    onMac("stay-here", "Nunca sai daqui"),
    ...(there === "Mac"
      ? [{ id: "projects-here", title: "Pastas dos projetos", says: projectTexts.about, rows: [] }]
      : []),
    ...(there === "Mac" && !read
      ? []
      : [onMac("project-folders", there === "Mac" ? "Pastas no Mac" : "Pastas dos projetos")]),
    {
      id: "connection",
      title: `Conexão com o ${there}`,
      says: there === "Mac" ? texts.macOpens : texts.onMac,
      rows: [],
    },
    { id: "terminal", title: "No terminal", says: texts.terminal, rows: [] },
    { id: "log", title: "Log", says: texts.log, rows: [logRow(log)] },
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
