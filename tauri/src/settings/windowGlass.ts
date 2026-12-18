import { invoke } from "@tauri-apps/api/core";

export type GlassWord = "mica" | "acrylic" | "nenhum";

export type GlassChoice = {
  glass: GlassWord;
  label: string;
  chosen: boolean;
  whyNot: string | null;
};

export type GlassView = { choices: GlassChoice[]; inUse: GlassWord; nextOpening: boolean };

export type GlassState =
  | { state: "reading" }
  | { state: "read"; view: GlassView; saving: boolean; problem: string | null }
  | { state: "unreadable"; problem: string };

export type GlassSource = {
  read: () => Promise<GlassView>;
  choose: (glass: GlassWord) => Promise<GlassView>;
  inUse: () => Promise<GlassWord>;
};

export const glassTexts = {
  title: "Janela",
  says: "O fundo da janela da Bridge. Com o Mica ou o Acrylic, a cor da área de trabalho passa por trás dos cartões, como nas janelas do próprio Windows.",
  name: "Vidro da janela",
  reading: "Lendo o vidro da janela…",
  nextOpening: "Vale quando a Bridge abrir de novo.",
  about: {
    mica: "O material das janelas do Windows 11: a cor do papel de parede, bem de leve.",
    acrylic: "Um vidro fosco: o que está atrás da janela aparece desfocado.",
    nenhum: "O fundo de sempre da Bridge, sem efeito do Windows.",
  },
} as const;

const words: readonly GlassWord[] = ["mica", "acrylic", "nenhum"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseGlassWord(value: unknown): GlassWord | null {
  return words.find((word) => word === value) ?? null;
}

function parseChoice(value: unknown): GlassChoice | null {
  if (!isRecord(value)) return null;
  const glass = parseGlassWord(value["glass"]);
  const label = value["label"];
  const chosen = value["chosen"];
  const whyNot = value["whyNot"] ?? null;
  if (glass === null || typeof label !== "string" || typeof chosen !== "boolean") return null;
  if (whyNot !== null && typeof whyNot !== "string") return null;
  return { glass, label, chosen, whyNot };
}

export function parseGlassView(value: unknown): GlassView | null {
  if (!isRecord(value)) return null;
  const inUse = parseGlassWord(value["inUse"]);
  const nextOpening = value["nextOpening"];
  const list = value["choices"];
  if (inUse === null || typeof nextOpening !== "boolean" || !Array.isArray(list)) return null;
  const choices: GlassChoice[] = [];
  for (const item of list) {
    const choice = parseChoice(item);
    if (!choice) return null;
    choices.push(choice);
  }
  return { choices, inUse, nextOpening };
}

function said(error: unknown): string {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : "erro sem texto";
}

async function checked(answer: Promise<unknown>): Promise<GlassView> {
  let value: unknown;
  try {
    value = await answer;
  } catch (error) {
    throw new Error(said(error), { cause: error });
  }
  const view = parseGlassView(value);
  if (!view)
    throw new Error("O núcleo mandou o vidro da janela numa forma que a tela não conhece.");
  return view;
}

export const coreGlass: GlassSource = {
  read: () => checked(invoke("glass_choices")),
  choose: (glass) => checked(invoke("choose_glass", { word: glass })),
  inUse: async () => parseGlassWord(await invoke("glass_in_use")) ?? "nenhum",
};

export function chosenOf(view: GlassView): GlassWord {
  return view.choices.find((choice) => choice.chosen)?.glass ?? "nenhum";
}

export function glassLines(state: GlassState): string[] {
  switch (state.state) {
    case "reading":
      return [glassTexts.reading];
    case "unreadable":
      return [state.problem];
    case "read": {
      const lines: string[] = [glassTexts.about[chosenOf(state.view)]];
      if (state.view.nextOpening) lines.push(glassTexts.nextOpening);
      for (const choice of state.view.choices) {
        if (choice.whyNot) lines.push(`${choice.label}: ${choice.whyNot}`);
      }
      if (state.problem) lines.push(state.problem);
      return lines;
    }
  }
}

export function markRoot(root: { dataset: DOMStringMap }, glass: GlassWord): void {
  if (glass === "nenhum") delete root.dataset["glass"];
  else root.dataset["glass"] = glass;
}
