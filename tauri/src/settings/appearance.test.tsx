import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { AppearanceCardView } from "./AppearanceCard.tsx";
import {
  appearanceTexts,
  paintTheme,
  parseAppearance,
  themeBook,
  themeItems,
  themeNow,
  type AppearanceView,
  type ThemedRoot,
} from "./appearance.ts";

function fakeRoot(): ThemedRoot & { values: Map<string, string> } {
  const values = new Map<string, string>([["--windows-accent-on-light", "#005fb8"]]);
  return {
    values,
    dataset: {},
    style: {
      get length() {
        return values.size;
      },
      item: (index) => [...values.keys()][index] ?? "",
      setProperty: (name, value) => {
        values.set(name, value ?? "");
      },
      removeProperty: (name) => {
        const before = values.get(name) ?? "";
        values.delete(name);
        return before;
      },
    },
  };
}

const view: AppearanceView = { mode: "sistema", dark: "nocturne-rose", light: null };

test("only a known mode and a theme id or nothing come in as the appearance", () => {
  expect(parseAppearance(view)).toEqual(view);
  expect(parseAppearance({ mode: "claro" })).toEqual({ mode: "claro", dark: null, light: null });
  expect(parseAppearance({ mode: "auto", dark: null, light: null })).toBeNull();
  expect(parseAppearance({ mode: "escuro", dark: 3, light: null })).toBeNull();
  expect(parseAppearance(null)).toBeNull();
});

test("each picker offers every theme in the file on its own side, all 44 once, as the Mac does", () => {
  const dark = themeItems(themeBook, "dark", "").slice(1);
  const light = themeItems(themeBook, "light", "").slice(1);
  expect(themeBook.themes).toHaveLength(44);
  expect(dark.every((item) => item.theme?.appearance === "dark")).toBe(true);
  expect(light.every((item) => item.theme?.appearance === "light")).toBe(true);
  expect([...dark, ...light].map((item) => item.id).toSorted()).toEqual(
    themeBook.themes.map((theme) => theme.id).toSorted(),
  );
});

test("the Mac offers the same themes: it filters the same Resources/themes.json by side, with no list of its own", () => {
  const swift = readFileSync(
    new URL("../../../Sources/BridgeCore/ThemeChoice.swift", import.meta.url),
    "utf8",
  );
  expect(swift).toMatch(
    /public static func offered\(in book: ThemeBook, side: ThemeSide\) -> \[ColorTheme\] \{\s*book\.themes\.filter \{ \$0\.appearance == side \}\s*\}/,
  );
  for (const theme of themeBook.themes) expect(swift).not.toContain(`"${theme.id}"`);
});

test("each side lists the Bridge look first, then its themes in the file's order, and the search finds by name", () => {
  const dark = themeBook.themes
    .filter((theme) => theme.appearance === "dark")
    .map((theme) => theme.id);
  expect(themeItems(themeBook, "dark", "").map((item) => item.id)).toEqual(["bridge", ...dark]);
  expect(themeItems(themeBook, "dark", " NOCTÚRNE ").map((item) => item.id)).toEqual([
    "nocturne-rose",
  ]);
  expect(themeItems(themeBook, "dark", "abyssal").map((item) => item.id)).toEqual([
    "abyssal-trench",
  ]);
  expect(themeItems(themeBook, "light", "abyssal")).toEqual([]);
  expect(themeItems(themeBook, "dark", "zzz")).toEqual([]);
});

test("the theme on screen follows the mode and the side of the system", () => {
  expect(themeNow(themeBook, view, true)?.id).toBe("nocturne-rose");
  expect(themeNow(themeBook, view, false)).toBeNull();
  expect(themeNow(themeBook, { ...view, mode: "escuro" }, false)?.id).toBe("nocturne-rose");
  expect(themeNow(themeBook, { ...view, mode: "claro" }, true)).toBeNull();
  expect(
    themeNow(themeBook, { mode: "escuro", dark: "sunlit-parchment", light: null }, true),
  ).toBeNull();
});

test("painting a theme sets its variables and mark, and the Bridge look takes them all off", () => {
  const root = fakeRoot();
  const rose = themeNow(themeBook, view, true);
  paintTheme(root, rose);
  expect(root.dataset["theme"]).toBe("nocturne-rose");
  expect(root.values.get("--theme-bg")).toBe(rose?.colors["bg"]);
  expect(root.values.has("--theme-on-accent")).toBe(true);
  expect(root.values.has("--theme-live-text")).toBe(true);
  paintTheme(root, null);
  expect(root.dataset["theme"]).toBeUndefined();
  expect([...root.values.keys()]).toEqual(["--windows-accent-on-light"]);
});

test("the card says the agreed words, marks the choices and shows the Bridge look first", () => {
  const page = renderToStaticMarkup(
    <AppearanceCardView
      state={{ state: "read", view, saving: false, problem: null }}
      onMode={() => {}}
      onTheme={() => {}}
    />,
  );
  for (const words of [
    appearanceTexts.title,
    appearanceTexts.says,
    appearanceTexts.mode,
    appearanceTexts.dark,
    appearanceTexts.light,
    appearanceTexts.search,
    appearanceTexts.bridgeSays,
    appearanceTexts.keeps,
    "Sistema",
    "Escuro",
    "Claro",
    "Nocturne Rose",
    "Sunlit Parchment",
  ]) {
    expect(page).toContain(words);
  }
  expect(page.match(/aria-pressed="true"/g)?.length).toBe(3);
  expect(page.indexOf("Bridge</span>")).toBeLessThan(page.indexOf("Channels Dark"));
});

test("each thumbnail draws like the Mac one: the theme's ground, a card and four dots, and the Bridge look on its own side", () => {
  const page = renderToStaticMarkup(
    <AppearanceCardView
      state={{ state: "read", view, saving: false, problem: null }}
      onMode={() => {}}
      onTheme={() => {}}
    />,
  );
  const rose = themeBook.themes.find((theme) => theme.id === "nocturne-rose");
  expect(rose).toBeDefined();
  for (const token of ["bg", "bg-2", "accent", "live", "decide", "alert"]) {
    expect(page).toContain(`background:${rose?.colors[token] ?? "missing"}`);
  }
  expect(page.match(/data-token=/g)?.length).toBe(4 * themeBook.themes.length);
  expect(page).toContain('class="theme-thumb bridge-thumb" data-side="dark"');
  expect(page).toContain('class="theme-thumb bridge-thumb" data-side="light"');
  expect(page).not.toContain("<svg");
});
