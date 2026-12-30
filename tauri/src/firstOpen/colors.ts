import type { CSSProperties } from "react";
import palette from "../../../Resources/first-open.json";
import type { ColorTheme, ThemeSide } from "../design/themes.ts";
import type { ColorName } from "./shapes.ts";

export type Colors = Record<ColorName, string>;

type Entry = { dark: string; light: string; theme?: string };

const entries: readonly [string, Entry][] = Object.entries(palette.colors);

export function colorsOf(side: ThemeSide, theme: ColorTheme | null): Colors {
  const chosen: Colors = Object.assign(
    {},
    ...entries.map(([name, entry]) => ({
      [name]: (entry.theme && theme?.colors[entry.theme]) || entry[side],
    })),
  );
  return chosen;
}

export function cssColors(colors: Colors): CSSProperties {
  return Object.assign(
    {},
    ...Object.entries(colors).map(([name, color]) => ({
      [`--first-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`]: color,
    })),
  );
}
