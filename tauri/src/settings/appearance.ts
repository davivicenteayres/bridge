import { invoke } from "@tauri-apps/api/core";
import bundled from "../../../Resources/themes.json";
import bundledSizes from "../../../Resources/text-sizes.json";
import {
  BRIDGE_THEME,
  derivedOf,
  parseThemeBook,
  type ColorTheme,
  type ThemeBook,
  type ThemeSide,
} from "../design/themes.ts";

export type Mode = "sistema" | "escuro" | "claro";

export type Motion = "completo" | "reduzido";

export type TextSize = { id: string; name: string; scale: number };

export type AppearanceView = {
  mode: Mode;
  dark: string | null;
  light: string | null;
  size: string;
  motion: Motion;
};

export type AppearanceState =
  | { state: "reading" }
  | { state: "read"; view: AppearanceView; saving: boolean; problem: string | null }
  | { state: "unreadable"; problem: string };

export type AppearanceSource = {
  read: () => Promise<AppearanceView>;
  chooseMode: (mode: Mode) => Promise<AppearanceView>;
  chooseTheme: (side: ThemeSide, id: string) => Promise<AppearanceView>;
  chooseTextSize: (id: string) => Promise<AppearanceView>;
  chooseMotion: (motion: Motion) => Promise<AppearanceView>;
};

export const appearanceTexts = {
  title: "Aparência",
  says: "Como a Bridge fica neste Windows.",
  mode: "Modo",
  modes: { sistema: "Sistema", escuro: "Escuro", claro: "Claro" },
  dark: "Tema escuro",
  light: "Tema claro",
  search: "Buscar tema",
  bridge: "Bridge",
  bridgeSays: "o visual de sempre",
  nothingFound: "Nenhum tema com esse nome.",
  reading: "Lendo a aparência…",
  keeps: "Cada computador guarda a sua escolha.",
  textSize: "Tamanho do texto",
  motion: "Movimento",
  motions: { completo: "Completo", reduzido: "Reduzido" },
  motionNote: "Os Efeitos de animação desligados no Windows valem sempre.",
} as const;

export const modes: readonly Mode[] = ["sistema", "escuro", "claro"];

export const motions: readonly Motion[] = ["completo", "reduzido"];

export const textSizes: readonly TextSize[] = bundledSizes.sizes;

export const themeBook: ThemeBook = parseThemeBook(bundled) ?? { tokens: [], themes: [], left: [] };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseMode(value: unknown): Mode | null {
  return modes.find((mode) => mode === value) ?? null;
}

function themeId(value: unknown): string | null | undefined {
  if (value === null) return null;
  return typeof value === "string" ? value : undefined;
}

export function parseAppearance(value: unknown): AppearanceView | null {
  if (!isRecord(value)) return null;
  const mode = parseMode(value["mode"]);
  const dark = themeId(value["dark"] ?? null);
  const light = themeId(value["light"] ?? null);
  const size = textSizes.find((item) => item.id === value["size"])?.id;
  const motion = motions.find((item) => item === value["motion"]);
  if (mode === null || dark === undefined || light === undefined) return null;
  if (size === undefined || motion === undefined) return null;
  return { mode, dark, light, size, motion };
}

function said(error: unknown): string {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : "erro sem texto";
}

async function checked(answer: Promise<unknown>): Promise<AppearanceView> {
  let value: unknown;
  try {
    value = await answer;
  } catch (error) {
    throw new Error(said(error), { cause: error });
  }
  const view = parseAppearance(value);
  if (!view) throw new Error("O núcleo mandou a aparência numa forma que a tela não conhece.");
  return view;
}

export const coreAppearance: AppearanceSource = {
  read: () => checked(invoke("appearance")),
  chooseMode: (mode) => checked(invoke("choose_mode", { word: mode })),
  chooseTheme: (side, id) => checked(invoke("choose_theme", { side, id })),
  chooseTextSize: (id) => checked(invoke("choose_text_size", { word: id })),
  chooseMotion: (motion) => checked(invoke("choose_motion", { word: motion })),
};

const kept = new WeakMap<AppearanceSource, AppearanceView>();

export function keptAppearance(source: AppearanceSource): AppearanceState {
  const view = kept.get(source);
  return view ? { state: "read", view, saving: false, problem: null } : { state: "reading" };
}

export function keepAppearance(source: AppearanceSource, state: AppearanceState): AppearanceState {
  if (state.state === "read" && !state.saving) kept.set(source, state.view);
  return state;
}

export async function readAppearance(source: AppearanceSource): Promise<AppearanceState> {
  try {
    const view = await source.read();
    return { state: "read", view, saving: false, problem: null };
  } catch (error) {
    return { state: "unreadable", problem: said(error) };
  }
}

export async function warmAppearance(source: AppearanceSource = coreAppearance): Promise<void> {
  keepAppearance(source, await readAppearance(source));
}

export function afterReading(
  first: AppearanceState,
  now: AppearanceState,
  read: AppearanceState,
): AppearanceState {
  if (now !== first) return now;
  return JSON.stringify(now) === JSON.stringify(read) ? now : read;
}

export type AppearanceChoice = {
  next: AppearanceView;
  save: () => Promise<AppearanceView>;
};

export function modeChoice(
  source: AppearanceSource,
  now: AppearanceView,
  mode: Mode,
): AppearanceChoice | null {
  if (now.mode === mode) return null;
  return { next: { ...now, mode }, save: () => source.chooseMode(mode) };
}

export function themeChoice(
  source: AppearanceSource,
  now: AppearanceView,
  side: ThemeSide,
  id: string,
): AppearanceChoice | null {
  if ((now[side] ?? BRIDGE_THEME) === id) return null;
  const next = { ...now, [side]: id === BRIDGE_THEME ? null : id };
  return { next, save: () => source.chooseTheme(side, id) };
}

export function textSizeChoice(
  source: AppearanceSource,
  now: AppearanceView,
  size: string,
): AppearanceChoice | null {
  if (now.size === size) return null;
  return { next: { ...now, size }, save: () => source.chooseTextSize(size) };
}

export function motionChoice(
  source: AppearanceSource,
  now: AppearanceView,
  motion: Motion,
): AppearanceChoice | null {
  if (now.motion === motion) return null;
  return { next: { ...now, motion }, save: () => source.chooseMotion(motion) };
}

export function paintThenSave(
  before: AppearanceView,
  choice: AppearanceChoice,
  show: (state: AppearanceState) => void,
  paint: (view: AppearanceView) => void,
): Promise<void> {
  show({ state: "read", view: choice.next, saving: true, problem: null });
  paint(choice.next);
  return choice.save().then(
    (view) => {
      show({ state: "read", view, saving: false, problem: null });
      paint(view);
    },
    (error: unknown) => {
      show({ state: "read", view: before, saving: false, problem: said(error) });
      paint(before);
    },
  );
}

export type ThemeItem = { id: string; name: string; theme: ColorTheme | null };

function plain(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .trim();
}

export function themeItems(book: ThemeBook, side: ThemeSide, query: string): ThemeItem[] {
  const items: ThemeItem[] = [
    { id: BRIDGE_THEME, name: appearanceTexts.bridge, theme: null },
    ...book.themes
      .filter((theme) => theme.appearance === side)
      .map((theme) => ({ id: theme.id, name: theme.name, theme })),
  ];
  const wanted = plain(query);
  return wanted === "" ? items : items.filter((item) => plain(item.name).includes(wanted));
}

export function paintedColors(theme: ColorTheme): [string, string][] {
  const derived = derivedOf(theme);
  return [...Object.entries(theme.colors), ...Object.entries(derived ?? {})].map(
    ([token, color]) => [`--theme-${token}`, color],
  );
}

export type ThemedRoot = {
  dataset: DOMStringMap;
  style: Pick<CSSStyleDeclaration, "setProperty" | "removeProperty" | "length" | "item">;
};

export function paintTheme(root: ThemedRoot, theme: ColorTheme | null): void {
  const old: string[] = [];
  for (let index = 0; index < root.style.length; index += 1) {
    const name = root.style.item(index);
    if (name.startsWith("--theme-")) old.push(name);
  }
  for (const name of old) root.style.removeProperty(name);
  if (theme === null) {
    delete root.dataset["theme"];
    return;
  }
  for (const [name, color] of paintedColors(theme)) root.style.setProperty(name, color);
  root.dataset["theme"] = theme.id;
}

export function themeNow(
  book: ThemeBook,
  view: AppearanceView,
  systemDark: boolean,
): ColorTheme | null {
  const dark = view.mode === "escuro" || (view.mode === "sistema" && systemDark);
  const id = dark ? view.dark : view.light;
  const theme = book.themes.find((item) => item.id === id) ?? null;
  return theme !== null && theme.appearance === (dark ? "dark" : "light") ? theme : null;
}

export function paintText(root: ThemedRoot, view: AppearanceView): void {
  const scale = textSizes.find((item) => item.id === view.size)?.scale ?? 1;
  if (scale === 1) root.style.removeProperty("--text-scale");
  else root.style.setProperty("--text-scale", String(scale));
  if (view.motion === "reduzido") root.dataset["motion"] = "reduzido";
  else delete root.dataset["motion"];
}

let chosen: AppearanceView | null = null;

export function followChoice(
  root: ThemedRoot,
  view: AppearanceView,
  systemDark: () => boolean,
): void {
  chosen = view;
  paintTheme(root, themeNow(themeBook, view, systemDark()));
  paintText(root, view);
}

export function startFollowing(root: ThemedRoot): void {
  const dark = window.matchMedia("(prefers-color-scheme: dark)");
  dark.addEventListener("change", () => {
    if (chosen !== null) paintTheme(root, themeNow(themeBook, chosen, dark.matches));
  });
}

export function gridID(side: ThemeSide): string {
  return `appearance-${side}`;
}

export type ScrollRoot = {
  getElementById: (
    id: string,
  ) => { scrollIntoView: (options: ScrollIntoViewOptions) => void } | null;
};

export function scrollToDemoTarget(root: ScrollRoot, id: unknown): boolean {
  if (typeof id !== "string") return false;
  const target = root.getElementById(id);
  if (target === null) return false;
  target.scrollIntoView({ block: "start" });
  return true;
}

export type ResizeSource = {
  addEventListener: (type: "resize", listener: () => void) => void;
  removeEventListener: (type: "resize", listener: () => void) => void;
};

export function holdDemoTarget(root: ScrollRoot, sizes: ResizeSource, id: unknown): () => void {
  if (!scrollToDemoTarget(root, id)) return () => {};
  const again = () => void scrollToDemoTarget(root, id);
  sizes.addEventListener("resize", again);
  return () => sizes.removeEventListener("resize", again);
}

export const demoScrollTarget = (): Promise<unknown> => invoke("demo_scroll_to");
