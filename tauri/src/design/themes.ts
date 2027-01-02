export const BRIDGE_THEME = "bridge";

export type ThemeSide = "dark" | "light";

export type ColorTheme = {
  id: string;
  name: string;
  appearance: ThemeSide;
  colors: Record<string, string>;
};

export const pillStates = ["live", "decide", "alert"] as const;

export type Derived = {
  "on-accent": string;
  "on-live": string;
  "on-alert": string;
  "live-text": string;
  "decide-text": string;
  "alert-text": string;
};

export type BundledTheme = ColorTheme & { derived: Derived };

export type LeftOut = { id: string; name: string; why: string };

export type ThemeBook = { tokens: string[]; themes: ColorTheme[]; left: LeftOut[] };

const themeId = /^[a-z0-9-]{1,64}$/;
const tokenName = /^[a-z0-9-]{1,32}$/;
const hex = /^#[0-9a-f]{6}$/;
const rgba = /^rgb\((\d{1,3}) (\d{1,3}) (\d{1,3}) \/ (0|1|0?\.\d{1,4})\)$/;

export const measuredTokens = [
  "bg",
  "bg-2",
  "ink",
  "ink-2",
  "ink-3",
  "accent",
  "live",
  "decide",
  "alert",
] as const;

export const pillTint = 0.15;
export const pillTextLeast = 4.5;

const inkStep = 0.05;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function isThemeId(id: string): boolean {
  return themeId.test(id);
}

export function isColor(value: string): boolean {
  if (hex.test(value)) return true;
  const parts = rgba.exec(value);
  if (parts === null) return false;
  return parts.slice(1, 4).every((part) => Number(part) <= 255);
}

function stringList(value: unknown): string[] | null {
  if (!Array.isArray(value)) return null;
  const list = value.filter((item): item is string => typeof item === "string");
  return list.length === value.length ? list : null;
}

function readTheme(value: unknown, tokens: string[]): ColorTheme | null {
  if (!isRecord(value)) return null;
  const { id, name, appearance, colors } = value;
  if (typeof id !== "string" || !isThemeId(id) || id === BRIDGE_THEME) return null;
  if (typeof name !== "string" || name.trim().length === 0) return null;
  const side: ThemeSide | null =
    appearance === "dark" || appearance === "light" ? appearance : null;
  if (side === null) return null;
  if (!isRecord(colors) || Object.keys(colors).length !== tokens.length) return null;
  const read: Record<string, string> = {};
  for (const token of tokens) {
    const color = colors[token];
    if (typeof color !== "string" || !isColor(color)) return null;
    read[token] = color;
  }
  for (const token of measuredTokens) {
    if (!hex.test(read[token] ?? "")) return null;
  }
  const theme: ColorTheme = { id, name, appearance: side, colors: read };
  const derived = value["derived"];
  if (derived === undefined) return theme;
  const expected = derivedOf(theme);
  if (!isRecord(derived) || expected === null) return null;
  const same =
    Object.keys(derived).length === Object.keys(expected).length &&
    Object.entries(expected).every(([key, color]) => derived[key] === color);
  return same ? theme : null;
}

function readLeftOut(value: unknown): LeftOut | null {
  if (!isRecord(value)) return null;
  const { id, name, why } = value;
  if (typeof id !== "string" || typeof name !== "string" || typeof why !== "string") return null;
  return { id, name, why };
}

export function parseThemeBook(value: unknown): ThemeBook | null {
  if (!isRecord(value)) return null;
  const tokens = stringList(value["tokens"]);
  const themes = value["themes"];
  const left = value["left"] ?? [];
  if (tokens === null || !Array.isArray(themes) || !Array.isArray(left)) return null;
  if (!measuredTokens.every((token) => tokens.includes(token))) return null;
  if (!tokens.every((token) => tokenName.test(token)) || new Set(tokens).size !== tokens.length) {
    return null;
  }
  const read = themes.map((theme) => readTheme(theme, tokens));
  const kept = read.filter((theme): theme is ColorTheme => theme !== null);
  const ids = new Set(kept.map((theme) => theme.id));
  if (kept.length !== themes.length || ids.size !== kept.length) return null;
  const leftOut = left.map(readLeftOut).filter((item): item is LeftOut => item !== null);
  return { tokens, themes: kept, left: leftOut };
}

export function chosenTheme(book: ThemeBook, id: string | null): ColorTheme | null {
  if (id === null || !isThemeId(id)) return null;
  return book.themes.find((theme) => theme.id === id) ?? null;
}

type Rgb = [number, number, number];

function rgbOf(color: string): Rgb {
  const value = Number.parseInt(color.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

function channel(value: number): number {
  const c = value / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

function luminance([r, g, b]: Rgb): number {
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

function ratioOf(a: Rgb, b: Rgb): number {
  const one = luminance(a);
  const other = luminance(b);
  return (Math.max(one, other) + 0.05) / (Math.min(one, other) + 0.05);
}

export function contrast(a: string, b: string): number {
  return ratioOf(rgbOf(a), rgbOf(b));
}

function mixed(top: Rgb, under: Rgb, share: number): Rgb {
  return [0, 1, 2].map((i) =>
    Math.round((top[i] ?? 0) * share + (under[i] ?? 0) * (1 - share)),
  ) as Rgb;
}

export function onAccent(accent: string): "#000000" | "#ffffff" {
  return contrast("#000000", accent) >= contrast("#ffffff", accent) ? "#000000" : "#ffffff";
}

function hexOf([r, g, b]: Rgb): string {
  return `#${[r, g, b].map((part) => part.toString(16).padStart(2, "0")).join("")}`;
}

export function pillText(theme: ColorTheme, state: (typeof pillStates)[number]): string | null {
  const color = rgbOf(theme.colors[state] ?? "#000000");
  const ink = rgbOf(theme.colors["ink"] ?? "#000000");
  const pill = mixed(color, rgbOf(theme.colors["bg-2"] ?? "#000000"), pillTint);
  for (let step = 0; step <= 1 / inkStep; step += 1) {
    const text = mixed(ink, color, step * inkStep);
    if (ratioOf(text, pill) >= pillTextLeast) return hexOf(text);
  }
  return null;
}

export function derivedOf(theme: ColorTheme): Derived | null {
  const live = pillText(theme, "live");
  const decide = pillText(theme, "decide");
  const alert = pillText(theme, "alert");
  if (live === null || decide === null || alert === null) return null;
  const accent = theme.colors["accent"] ?? "#000000";
  return {
    "on-accent": onAccent(accent),
    "on-live": onAccent(theme.colors["live"] ?? "#000000"),
    "on-alert": onAccent(theme.colors["alert"] ?? "#000000"),
    "live-text": live,
    "decide-text": decide,
    "alert-text": alert,
  };
}

function shown(ratio: number): string {
  return `${ratio.toFixed(2).replace(".", ",")}:1`;
}

export function contrastProblems(theme: ColorTheme): string[] {
  const color = (token: string): string => theme.colors[token] ?? "#000000";
  const problems: string[] = [];
  const need = (what: string, ratio: number, floor: number): void => {
    if (ratio < floor) problems.push(`${what}: ${shown(ratio)}, abaixo de ${shown(floor)}`);
  };
  need("ink sobre bg", contrast(color("ink"), color("bg")), 4.5);
  need("ink sobre bg-2", contrast(color("ink"), color("bg-2")), 4.5);
  need("ink-2 sobre bg-2", contrast(color("ink-2"), color("bg-2")), 4.5);
  need("ink-3 sobre bg-2", contrast(color("ink-3"), color("bg-2")), 3);
  for (const state of pillStates) {
    if (pillText(theme, state) === null)
      problems.push(`selo ${state}: nem o ink chega a ${shown(pillTextLeast)}`);
  }
  const accent = color("accent");
  need(`${onAccent(accent)} sobre accent`, contrast(onAccent(accent), accent), 4.5);
  return problems;
}

export function hueOf(color: string): number {
  const [r, g, b] = rgbOf(color).map((part) => part / 255) as Rgb;
  const high = Math.max(r, g, b);
  const low = Math.min(r, g, b);
  const span = high - low;
  if (span === 0) return 0;
  const turn =
    high === r ? ((g - b) / span + 6) % 6 : high === g ? (b - r) / span + 2 : (r - g) / span + 4;
  return turn * 60;
}

export const stateHues: Record<(typeof pillStates)[number], readonly [number, number]> = {
  live: [65, 170],
  decide: [25, 65],
  alert: [330, 25],
};

export const stateHueGap = 15;

export function inHueBand(hue: number, [from, to]: readonly [number, number]): boolean {
  return from <= to ? hue >= from && hue < to : hue >= from || hue < to;
}

export function hueGap(a: number, b: number): number {
  const turn = Math.abs(a - b) % 360;
  return Math.min(turn, 360 - turn);
}

export type StateNumbers = {
  hue: Record<(typeof pillStates)[number], number>;
  closestStates: number;
  stateOnCard: number;
  textOnCard: number;
  textOnPill: number;
  onAccent: number;
};

export function stateNumbers(theme: ColorTheme): StateNumbers {
  const color = (token: string): string => theme.colors[token] ?? "#000000";
  const derived = derivedOf(theme);
  const card = rgbOf(color("bg-2"));
  const hue = {
    live: hueOf(color("live")),
    decide: hueOf(color("decide")),
    alert: hueOf(color("alert")),
  };
  let textOnCard = derived === null ? 1 : Infinity;
  let textOnPill = derived === null ? 1 : Infinity;
  for (const state of derived === null ? [] : pillStates) {
    const text = rgbOf(derived?.[`${state}-text`] ?? "#000000");
    const pill = mixed(rgbOf(color(state)), card, pillTint);
    textOnCard = Math.min(textOnCard, ratioOf(text, card));
    textOnPill = Math.min(textOnPill, ratioOf(text, pill));
  }
  return {
    hue,
    closestStates: Math.min(
      hueGap(hue.live, hue.decide),
      hueGap(hue.decide, hue.alert),
      hueGap(hue.live, hue.alert),
    ),
    stateOnCard: Math.min(...pillStates.map((state) => ratioOf(rgbOf(color(state)), card))),
    textOnCard,
    textOnPill,
    onAccent: contrast(onAccent(color("accent")), color("accent")),
  };
}

export function stateProblems(theme: ColorTheme): string[] {
  const numbers = stateNumbers(theme);
  const problems: string[] = [];
  for (const state of pillStates) {
    const [from, to] = stateHues[state];
    const hue = numbers.hue[state];
    if (!inHueBand(hue, stateHues[state])) {
      problems.push(`${state}: matiz ${Math.round(hue)}°, fora da faixa ${from}°–${to}°`);
    }
  }
  if (numbers.closestStates < stateHueGap) {
    problems.push(
      `dois estados a ${Math.round(numbers.closestStates)}° um do outro, abaixo de ${stateHueGap}°`,
    );
  }
  if (numbers.stateOnCard < 3) {
    problems.push(`cor de estado sobre o cartão: ${shown(numbers.stateOnCard)}, abaixo de 3,00:1`);
  }
  if (numbers.textOnCard < pillTextLeast) {
    problems.push(
      `texto de selo sobre o cartão: ${shown(numbers.textOnCard)}, abaixo de ${shown(pillTextLeast)}`,
    );
  }
  if (numbers.textOnPill < pillTextLeast) {
    problems.push(
      `texto de selo sobre o selo: ${shown(numbers.textOnPill)}, abaixo de ${shown(pillTextLeast)}`,
    );
  }
  if (numbers.onAccent < 4.5) {
    problems.push(`texto sobre o destaque: ${shown(numbers.onAccent)}, abaixo de 4,50:1`);
  }
  return problems;
}
