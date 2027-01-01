import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { AppearanceCard, AppearanceCardView } from "./AppearanceCard.tsx";
import {
  afterReading,
  followChoice,
  keepAppearance,
  keptAppearance,
  modeChoice,
  motionChoice,
  paintThenSave,
  textSizeChoice,
  themeChoice,
  gridID,
  paintText,
  paintTheme,
  holdDemoTarget,
  scrollToDemoTarget,
  parseAppearance,
  textSizes,
  themeBook,
  themeItems,
  themeNow,
  warmAppearance,
  type AppearanceChoice,
  type AppearanceSource,
  type AppearanceState,
  type AppearanceView,
  type ThemedRoot,
} from "./appearance.ts";
import { settingsLook } from "../words/settings.ts";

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

const view: AppearanceView = {
  mode: "sistema",
  dark: "nocturne-rose",
  light: null,
  size: "padrao",
  motion: "completo",
};

const plain = { size: "padrao", motion: "completo" } as const;

test("only a known mode and a theme id or nothing come in as the appearance", () => {
  expect(parseAppearance(view)).toEqual(view);
  expect(parseAppearance({ mode: "claro", ...plain })).toEqual({
    mode: "claro",
    dark: null,
    light: null,
    ...plain,
  });
  expect(parseAppearance({ ...view, size: "maximo", motion: "reduzido" })).toEqual({
    ...view,
    size: "maximo",
    motion: "reduzido",
  });
  for (const odd of [
    { size: "Maximo" },
    { size: 1.45 },
    { size: undefined },
    { motion: "reduced" },
    { motion: true },
  ])
    expect(parseAppearance({ ...view, ...odd })).toBeNull();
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
    themeNow(themeBook, { ...plain, mode: "escuro", dark: "sunlit-parchment", light: null }, true),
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
      onTextSize={() => {}}
      onMotion={() => {}}
    />,
  );
  for (const words of [
    settingsLook.title(),
    settingsLook.onWindows(),
    settingsLook.mode(),
    settingsLook.darkTheme(),
    settingsLook.lightTheme(),
    settingsLook.search(),
    settingsLook.usual(),
    settingsLook.keeps(),
    "Sistema",
    "Escuro",
    "Claro",
    "Nocturne Rose",
    "Sunlit Parchment",
    settingsLook.textSize(),
    settingsLook.motion(),
    settingsLook.motionWindows(),
    "Completo",
    "Reduzido",
    ...textSizes.map((size) => size.name),
  ]) {
    expect(page).toContain(words);
  }
  expect(page.match(/aria-pressed="true"/g)?.length).toBe(4);
  expect(page).toContain('<option value="padrao" selected="">Padrão</option>');
  expect(page).toContain('<select class="text-size" aria-label="Tamanho do texto"');
  expect(page.indexOf("Bridge</span>")).toBeLessThan(page.indexOf("Iris Dark"));
});

test("each thumbnail draws like the Mac one: the theme's ground, a card and four dots, and the Bridge look on its own side", () => {
  const page = renderToStaticMarkup(
    <AppearanceCardView
      state={{ state: "read", view, saving: false, problem: null }}
      onMode={() => {}}
      onTheme={() => {}}
      onTextSize={() => {}}
      onMotion={() => {}}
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

test("the sizes are the five of the shared file, with the Mac's names, smallest first", () => {
  expect(textSizes.map((size) => [size.id, size.name, size.scale])).toEqual([
    ["pequeno", "Pequeno", 0.91],
    ["padrao", "Padrão", 1],
    ["grande", "Grande", 1.14],
    ["maior", "Maior", 1.27],
    ["maximo", "Máximo", 1.45],
  ]);
  expect(settingsLook.textSize()).toBe("Tamanho do texto");
  expect(settingsLook.motion()).toBe("Movimento");
});

test("a chosen size and motion go on the page at once, and the default takes them off", () => {
  const root = fakeRoot();
  paintText(root, { ...view, size: "maximo", motion: "reduzido" });
  expect(root.values.get("--text-scale")).toBe("1.45");
  expect(root.dataset["motion"]).toBe("reduzido");
  paintText(root, view);
  expect(root.values.has("--text-scale")).toBe(false);
  expect(root.dataset["motion"]).toBeUndefined();
  followChoice(root, { ...view, size: "grande" }, () => false);
  expect(root.values.get("--text-scale")).toBe("1.14");
  expect([...root.values.keys()]).toEqual(["--windows-accent-on-light", "--text-scale"]);
});

test("the demo scrolls to the top of the grid it was asked for, and to nothing else", () => {
  const page = renderToStaticMarkup(
    <AppearanceCardView
      state={{ state: "read", view, saving: false, problem: null }}
      onMode={() => {}}
      onTheme={() => {}}
      onTextSize={() => {}}
      onMotion={() => {}}
    />,
  );
  const scrolled: [string, ScrollIntoViewOptions][] = [];
  const root = {
    getElementById: (id: string) =>
      page.includes(` id="${id}"`)
        ? { scrollIntoView: (options: ScrollIntoViewOptions) => void scrolled.push([id, options]) }
        : null,
  };
  expect(scrollToDemoTarget(root, gridID("dark"))).toBe(true);
  expect(scrollToDemoTarget(root, gridID("light"))).toBe(true);
  for (const odd of [null, undefined, 3, "appearance-blue"]) {
    expect(scrollToDemoTarget(root, odd)).toBe(false);
  }
  expect(scrolled).toEqual([
    ["appearance-dark", { block: "start" }],
    ["appearance-light", { block: "start" }],
  ]);
});

test("the demo keeps the grid at the top when the window changes size, and only in the demo", () => {
  let scrolled = 0;
  const root = {
    getElementById: (id: string) =>
      id === gridID("light") ? { scrollIntoView: () => void (scrolled += 1) } : null,
  };
  const listeners = new Set<() => void>();
  const sizes = {
    addEventListener: (_type: "resize", listener: () => void) => void listeners.add(listener),
    removeEventListener: (_type: "resize", listener: () => void) => void listeners.delete(listener),
  };
  holdDemoTarget(root, sizes, null)();
  expect([scrolled, listeners.size]).toEqual([0, 0]);
  const letGo = holdDemoTarget(root, sizes, gridID("light"));
  for (const listener of listeners) listener();
  expect([scrolled, listeners.size]).toEqual([2, 1]);
  letGo();
  expect(listeners.size).toBe(0);
});

test("the smoke asks for the same grids the page and the Mac name", () => {
  const smoke = readFileSync(new URL("../../../scripts/smoke-tauri.ps1", import.meta.url), "utf8");
  expect([gridID("dark"), gridID("light")]).toEqual(["appearance-dark", "appearance-light"]);
  expect(smoke).toContain('"--demo-scroll-to", "appearance-$side"');
});

const refused: AppearanceSource = {
  read: () => Promise.reject(new Error("sem disco")),
  chooseMode: () => Promise.reject(new Error("sem disco")),
  chooseTheme: () => Promise.reject(new Error("sem disco")),
  chooseTextSize: () => Promise.reject(new Error("sem disco")),
  chooseMotion: () => Promise.reject(new Error("sem disco")),
};

const everyChoice: [string, AppearanceChoice | null, Partial<AppearanceView>][] = [
  ["mode", modeChoice(refused, view, "escuro"), { mode: "escuro" }],
  ["theme", themeChoice(refused, view, "dark", "ember-hollow"), { dark: "ember-hollow" }],
  ["Bridge look", themeChoice(refused, view, "dark", "bridge"), { dark: null }],
  ["text size", textSizeChoice(refused, view, "maximo"), { size: "maximo" }],
  ["motion", motionChoice(refused, view, "reduzido"), { motion: "reduzido" }],
];

for (const [name, choice, change] of everyChoice) {
  test(`choosing a ${name} paints before the save answers, and a failed save goes back and says why`, async () => {
    if (choice === null) throw new Error("the choice changes nothing");
    const shown: AppearanceState[] = [];
    const painted: AppearanceView[] = [];
    const done = paintThenSave(
      view,
      choice,
      (state) => shown.push(state),
      (each) => painted.push(each),
    );
    const next = { ...view, ...change };
    expect(painted).toEqual([next]);
    expect(shown).toEqual([{ state: "read", view: next, saving: true, problem: null }]);
    await done;
    expect(painted).toEqual([next, view]);
    expect(shown.at(-1)).toEqual({ state: "read", view, saving: false, problem: "sem disco" });
  });
}

test("a saved choice ends with what the core answered, and choosing the same again does nothing", async () => {
  const answered = { ...view, dark: "ember-hollow" };
  const shown: AppearanceState[] = [];
  const source = { ...refused, chooseTheme: () => Promise.resolve(answered) };
  const choice = themeChoice(source, view, "dark", "ember-hollow");
  if (choice === null) throw new Error("the choice changes nothing");
  await paintThenSave(
    view,
    choice,
    (state) => shown.push(state),
    () => {},
  );
  expect(shown.at(-1)).toEqual({ state: "read", view: answered, saving: false, problem: null });
  expect(themeChoice(source, view, "light", "bridge")).toBeNull();
  expect(modeChoice(source, view, "sistema")).toBeNull();
});

test("an appearance already read is on the card from its first drawing", async () => {
  const source = { ...refused, read: () => Promise.resolve(view) };
  const drawn = () => renderToStaticMarkup(<AppearanceCard source={source} />);
  expect(drawn()).toContain(settingsLook.reading());
  await warmAppearance(source);
  expect(drawn()).toContain(settingsLook.textSize());
  expect(drawn()).not.toContain(settingsLook.reading());
  expect(drawn()).toContain('class="theme-choice"');
});

test("a choice still being saved, or a failed read, is not what the next opening shows", async () => {
  const source = { ...refused, read: () => Promise.reject(new Error("sem disco")) };
  await warmAppearance(source);
  keepAppearance(source, { state: "read", view, saving: true, problem: null });
  expect(keptAppearance(source)).toEqual({ state: "reading" });
  keepAppearance(source, { state: "read", view, saving: false, problem: "sem disco" });
  expect(keptAppearance(source)).toEqual({ state: "read", view, saving: false, problem: null });
});

test("a read that comes late does not undo a choice, and one with news is shown", () => {
  const first: AppearanceState = { state: "read", view, saving: false, problem: null };
  const other: AppearanceState = { ...first, view: { ...view, mode: "claro" } };
  expect(afterReading(first, first, structuredClone(first))).toBe(first);
  expect(afterReading(first, first, other)).toBe(other);
  expect(afterReading(first, other, structuredClone(first))).toBe(other);
});
