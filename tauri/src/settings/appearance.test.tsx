import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { AppearanceCardView } from "./AppearanceCard.tsx";
import {
  appearanceTexts,
  enabledThemes,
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

test("the four themes on until the sample is approved are the lead's, and all are in the file", () => {
  expect([...enabledThemes]).toEqual([
    "channels-dark",
    "channels-light",
    "nocturne-rose",
    "sunlit-parchment",
  ]);
  for (const id of enabledThemes)
    expect(themeBook.themes.some((theme) => theme.id === id)).toBe(true);
});

test("each side lists the Bridge look first, then only its own turned-on themes, and the search finds by name", () => {
  expect(themeItems(themeBook, "dark", "").map((item) => item.id)).toEqual([
    "bridge",
    "channels-dark",
    "nocturne-rose",
  ]);
  expect(themeItems(themeBook, "light", "").map((item) => item.id)).toEqual([
    "bridge",
    "channels-light",
    "sunlit-parchment",
  ]);
  expect(themeItems(themeBook, "dark", " NOCTÚRNE ").map((item) => item.id)).toEqual([
    "nocturne-rose",
  ]);
  expect(themeItems(themeBook, "dark", "abyssal")).toEqual([]);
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
  expect(page.match(/data-token=/g)?.length).toBe(4 * enabledThemes.length);
  expect(page).toContain('class="theme-thumb bridge-thumb" data-side="dark"');
  expect(page).toContain('class="theme-thumb bridge-thumb" data-side="light"');
  expect(page).not.toContain("<svg");
});
