import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
  BRIDGE_THEME,
  chosenTheme,
  contrast,
  contrastProblems,
  derivedOf,
  hueGap,
  hueOf,
  isColor,
  isThemeId,
  onAccent,
  parseThemeBook,
  pillStates,
  pillText,
  stateNumbers,
  type ColorTheme,
} from "./themes.ts";

const bundledIds = [
  "channels-oled",
  "channels-dark",
  "channels-light",
  "abyssal-trench",
  "alpine-milk",
  "basalt-shore",
  "buttercream-diner",
  "cathode-amber",
  "charcoal-atelier",
  "cinder-peak",
  "coastal-linen",
  "cobalt-foundry",
  "ember-hollow",
  "glacier-mint",
  "heliotrope-haze",
  "ink-meridian",
  "ivory-gallery",
  "juniper-smoke",
  "lavender-postcard",
  "merino-dark",
  "merino-light",
  "midnight-tundra",
  "misty-forest",
  "moss-cathedral",
  "neon-arcade",
  "newsprint-fog",
  "nocturne-rose",
  "orchard-breeze",
  "oxblood-library",
  "peach-veranda",
  "petrol-lagoon",
  "phosphor-archive",
  "polar-aurora",
  "porcelain-morning",
  "roasted-umber",
  "saffron-nightfall",
  "silver-point-dark",
  "silver-point-light",
  "sonoran-dusk",
  "static-noir",
  "sunlit-parchment",
  "terracotta-noon",
  "velvet-dusk",
  "whitby-bay",
];

const file: unknown = await Bun.file(
  new URL("../../../Resources/themes.json", import.meta.url),
).json();
const book = parseThemeBook(file);

function theme(id: string): ColorTheme {
  const found = book?.themes.find((item) => item.id === id);
  if (found === undefined) throw new Error(`sem o tema ${id}`);
  return found;
}

test("the bundled file reads whole, with the same ids the Swift and the Rust read", () => {
  expect(book).not.toBeNull();
  expect(book?.tokens).toHaveLength(33);
  expect(book?.themes.map((item) => item.id)).toEqual(bundledIds);
  expect(book?.left).toEqual([]);
});

test("every bundled theme passes the contrast floors and carries what follows from its colors", () => {
  for (const item of book?.themes ?? [])
    expect([item.id, contrastProblems(item)]).toEqual([item.id, []]);
  const raw = (file as { themes: { id: string; derived: unknown }[] }).themes;
  for (const item of book?.themes ?? []) {
    expect(raw.find((entry) => entry.id === item.id)?.derived).toEqual(derivedOf(item));
  }
});

test("a pill text keeps the state color when it reads, and leans to the ink only as far as 4.5:1", () => {
  expect(pillText(theme("channels-dark"), "live")).toBe("#32d074");
  expect(pillText(theme("channels-light"), "live")).toBe("#1d7344");
  expect(pillText(theme("silver-point-light"), "live")).toBe("#1d6d40");
  const light = theme("channels-light");
  const pill = "#d7e9e0";
  expect(contrast("#1d7344", pill)).toBeGreaterThanOrEqual(4.5);
  expect(contrast(light.colors["live"] ?? "", pill)).toBeLessThan(3);
});

test("a file whose derived colors disagree with its own colors reads as nothing", () => {
  const good = theme("channels-dark");
  const derived = derivedOf(good);
  const tokens = book?.tokens ?? [];
  expect(parseThemeBook({ tokens, themes: [{ ...good, derived }] })?.themes).toHaveLength(1);
  const off = { ...derived, "live-text": "#000000" };
  expect(parseThemeBook({ tokens, themes: [{ ...good, derived: off }] })).toBeNull();
});

test("the contrast is the WCAG ratio", () => {
  expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 5);
  expect(contrast("#ffffff", "#ffffff")).toBe(1);
  expect(contrast("#767676", "#ffffff")).toBeCloseTo(4.54, 2);
  expect(contrast("#ffffff", "#767676")).toBe(contrast("#767676", "#ffffff"));
});

test("the text on the accent is black or white, whichever reads better", () => {
  expect(onAccent("#8ab4ff")).toBe("#000000");
  expect(onAccent("#1a56db")).toBe("#ffffff");
  expect(onAccent("#ffb642")).toBe("#000000");
});

test("a theme under a floor is left out with each reason", () => {
  const dark = theme("channels-dark");
  const dim = { ...dark, colors: { ...dark.colors, "ink-3": "#303035" } };
  expect(contrastProblems(dim)).toEqual(["ink-3 sobre bg-2: 1,35:1, abaixo de 3,00:1"]);
  const murky = {
    ...dark,
    colors: { ...dark.colors, ink: "#2a2a2e", "ink-2": "#2a2a2e", alert: "#2a2a2e" },
  };
  expect(contrastProblems(murky)).toEqual([
    "ink sobre bg: 1,32:1, abaixo de 4,50:1",
    "ink sobre bg-2: 1,24:1, abaixo de 4,50:1",
    "ink-2 sobre bg-2: 1,24:1, abaixo de 4,50:1",
    "selo alert: nem o ink chega a 4,50:1",
  ]);
  expect(derivedOf(murky)).toBeNull();
});

test("only a plain id names a theme; the rest falls back to the Bridge look", () => {
  expect(isThemeId("channels-dark")).toBe(true);
  expect(isThemeId("a".repeat(64))).toBe(true);
  expect(isThemeId("a".repeat(65))).toBe(false);
  expect(isThemeId("")).toBe(false);
  expect(isThemeId("Channels-Dark")).toBe(false);
  expect(isThemeId("dark;color:red")).toBe(false);
  if (book === null) throw new Error("sem o arquivo");
  expect(chosenTheme(book, "channels-dark")?.name).toBe("Iris Dark");
  expect(chosenTheme(book, BRIDGE_THEME)).toBeNull();
  expect(chosenTheme(book, "gone-theme")).toBeNull();
  expect(chosenTheme(book, "../x")).toBeNull();
  expect(chosenTheme(book, null)).toBeNull();
});

test("a color is six hex digits or rgb with an alpha, nothing a style could break on", () => {
  expect(isColor("#18181b")).toBe(true);
  expect(isColor("rgb(255 255 255 / 0.06)")).toBe(true);
  expect(isColor("rgb(0 0 0 / 1)")).toBe(true);
  expect(isColor("#18181B")).toBe(false);
  expect(isColor("rgb(256 0 0 / 0.1)")).toBe(false);
  expect(isColor("red")).toBe(false);
  expect(isColor("#000000;background:url(x)")).toBe(false);
  expect(isColor("rgb(0 0 0 / 0.1)}")).toBe(false);
});

test("a book with a broken theme, a repeated id or a missing token reads as nothing", () => {
  const good = theme("channels-dark");
  const tokens = book?.tokens ?? [];
  expect(parseThemeBook({ tokens, themes: [good] })?.themes).toHaveLength(1);
  expect(parseThemeBook({ tokens, themes: [good, good] })).toBeNull();
  expect(parseThemeBook({ tokens, themes: [{ ...good, id: BRIDGE_THEME }] })).toBeNull();
  expect(parseThemeBook({ tokens, themes: [{ ...good, appearance: "dim" }] })).toBeNull();
  const { bg: _gone, ...withoutBg } = good.colors;
  expect(parseThemeBook({ tokens, themes: [{ ...good, colors: withoutBg }] })).toBeNull();
  expect(
    parseThemeBook({
      tokens,
      themes: [{ ...good, colors: { ...good.colors, ink: "rgb(0 0 0 / 1)" } }],
    }),
  ).toBeNull();
  expect(parseThemeBook({ tokens: ["bg"], themes: [] })).toBeNull();
  expect(parseThemeBook({ tokens: [...tokens, "x;y"], themes: [] })).toBeNull();
  expect(parseThemeBook({ tokens: [...tokens, "bg"], themes: [] })).toBeNull();
  expect(parseThemeBook({ tokens, themes: [{ ...good, name: "  " }] })).toBeNull();
  expect(parseThemeBook(null)).toBeNull();
});

test("every theme variable the tokens read comes in the first paint of every theme", () => {
  const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const read = new Set(
    [...css.matchAll(/var\(--theme-([a-z0-9-]+)\)/g)].map((match) => match[1] ?? ""),
  );
  expect(read.size).toBeGreaterThanOrEqual(15);
  const painted = new Set([
    ...(book?.tokens ?? []),
    "on-accent",
    "on-live",
    "on-alert",
    "live-text",
    "decide-text",
    "alert-text",
  ]);
  expect([...read].filter((name) => !painted.has(name))).toEqual([]);
});

test("a chosen theme changes the tokens only through the data-theme mark", () => {
  const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(style).not.toContain("--theme-");
  const start = css.indexOf(":root[data-theme] {");
  expect(start).toBeGreaterThan(0);
  const block = css.slice(start, css.indexOf("}", start));
  expect(css.replace(block, "")).not.toContain("--theme-");
  expect(css.indexOf(":root[data-theme] {")).toBeLessThan(css.indexOf(":root[data-glass] {"));
});

function flatCss(css: string): string {
  return css.replace(/\s+/g, " ").replace(/\( /g, "(").replace(/,? \)/g, ")");
}

test("a theme's cards are its bg-2 at the Mac's opacity: 97% on the light side and 86% on the dark side, like the Bridge look", () => {
  const flat = flatCss(readFileSync(new URL("./tokens.css", import.meta.url), "utf8"));
  const themed = flat.slice(flat.indexOf(":root[data-theme] {"));
  expect(themed.slice(0, themed.indexOf("}"))).toContain(
    "--glass: light-dark(rgb(from var(--theme-bg-2) r g b / 0.97), rgb(from var(--theme-bg-2) r g b / 0.86));",
  );
  const bridge =
    / --glass: light-dark\(rgb\(255 255 255 \/ ([0-9.]+)\), rgb\(18 16 20 \/ ([0-9.]+)\)\);/.exec(
      flat,
    );
  expect(bridge?.slice(1)).toEqual(["0.97", "0.86"]);
});

test("the page never paints with the system's Canvas or CanvasText directly, so a theme reaches every color", () => {
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(style).not.toMatch(/\bCanvas(Text)?\b/);
});

const mixedHex = (top: string, under: string, share: number): string =>
  `#${[1, 3, 5]
    .map((at) => {
      const [one, other] = [top, under].map((hex) => parseInt(hex.slice(at, at + 2), 16));
      const part = Math.round((one ?? 0) * share + (other ?? 0) * (1 - share));
      return part.toString(16).padStart(2, "0");
    })
    .join("")}`;

const onPage = (page: string, tints: readonly string[], glow: string, tint: number) => {
  const across = tints.map((color, at) => mixedHex(color, page, at === 2 ? tint * 0.8 : tint));
  return [...across, ...across.map((under) => mixedHex(glow, under, tint * 0.7))];
};

const warningReads = (text: string, tint: string, card: string) => {
  for (const back of [card, mixedHex(tint, card, 0.15)])
    expect(contrast(text, back)).toBeGreaterThanOrEqual(4.5);
};

test("a warning reads at 4.5:1 on every theme, on the plain card and on its own pill", () => {
  const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const darkens = Number(css.match(/var\(--theme-decide-text\) (\d+)%, #000/)?.[1]) / 100;
  const plain = css.match(/--orange-text: light-dark\((#\w{6}), (#\w{6})\)/);
  const orange = css.match(/--orange: light-dark\((#\w{6}), (#\w{6})\)/);
  for (const card of ["#ffffff", "#ececec"])
    warningReads(plain?.[1] ?? "", orange?.[1] ?? "", card);
  for (const card of ["#1f1f1f", "#333333"])
    warningReads(plain?.[2] ?? "", orange?.[2] ?? "", card);
  for (const item of book?.themes ?? []) {
    const own = derivedOf(item)?.["decide-text"] ?? "#000000";
    const text = item.appearance === "light" ? mixedHex(own, "#000000", darkens) : own;
    for (const card of ["bg", "bg-2"])
      warningReads(text, item.colors["decide"] ?? "", item.colors[card] ?? "");
  }
});

test("a warning on the page itself stands on a plate, and reads at 4.5:1 there, pressed or not", () => {
  const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const style = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  expect(style).toMatch(/\.spoke:has\(\.spoke-trouble\) \{\s+background: var\(--glass\);/);
  const darkens = Number(css.match(/var\(--theme-decide-text\) (\d+)%, #000/)?.[1]) / 100;
  const plates = [
    { text: "#9a3f00", ink: "#000000", plate: "#ffffff", glass: 0.97, tint: 0.3, page: "#ffffff" },
    { text: "#ff9f0a", ink: "#ffffff", plate: "#121014", glass: 0.86, tint: 0.22, page: "#1f1f1f" },
  ].map((one) => {
    const isLight = one.tint === 0.3;
    const tints = isLight ? ["#007aff", "#af52de", "#ff2d55"] : ["#0a84ff", "#bf5af2", "#ff375f"];
    return { ...one, id: "bridge", tints, glow: isLight ? "#34c759" : "#30d158", wash: 0.1 };
  });
  for (const item of book?.themes ?? []) {
    const isLight = item.appearance === "light";
    const own = derivedOf(item)?.["decide-text"] ?? "#000000";
    const color = (name: string) => item.colors[name] ?? "#000000";
    plates.push({
      id: item.id,
      text: isLight ? mixedHex(own, "#000000", darkens) : own,
      ink: isLight ? "#000000" : "#ffffff",
      plate: color("bg-2"),
      glass: isLight ? 0.97 : 0.86,
      tint: isLight ? 0.3 : 0.22,
      page: color("bg"),
      tints: [color("c-blue"), color("c-violet"), color("c-pink")],
      glow: color("c-green"),
      wash: Number(color("wash-2").match(/([0-9.]+)\)$/)?.[1]),
    });
  }
  const dim = plates.flatMap((one) =>
    onPage(one.page, one.tints, one.glow, one.tint).flatMap((under) => {
      const plate = mixedHex(one.plate, under, one.glass);
      const pressed = mixedHex(one.ink, plate, one.wash);
      const worst = Math.min(contrast(one.text, plate), contrast(one.text, pressed));
      return worst < 4.5 ? [`${one.id} ${worst.toFixed(2)}`] : [];
    }),
  );
  expect(dim).toEqual([]);
});

test("the text on a green or a red button reaches 4.5:1, in the Bridge's own look and in every theme", () => {
  const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const sides = (name: string): string[] => {
    const found = new RegExp(`--${name}: light-dark\\((#[0-9a-f]+), (#[0-9a-f]+)\\);`).exec(css);
    return [found?.[1] ?? "", found?.[2] ?? ""].map((color) =>
      color === "#fff" ? "#ffffff" : color,
    );
  };
  for (const name of ["green", "red"]) {
    const [fills, inks] = [sides(name), sides(`on-${name}`)];
    for (const side of [0, 1]) {
      expect(contrast(inks[side] ?? "", fills[side] ?? "")).toBeGreaterThanOrEqual(4.5);
    }
  }
  for (const item of book?.themes ?? []) {
    const derived = derivedOf(item);
    for (const state of ["live", "alert"] as const) {
      const ink = derived?.[`on-${state}`] ?? "";
      expect(contrast(ink, item.colors[state] ?? "")).toBeGreaterThanOrEqual(4.5);
    }
  }
});

const channels = (color: string) =>
  [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16));

const strength = (color: string) => {
  const parts = channels(color);
  return (Math.max(...parts) - Math.min(...parts)) / Math.max(...parts);
};

const over = (tint: string, card: string) => {
  const under = channels(card);
  const mixed = channels(tint).map((part, at) => Math.round(part * 0.15 + (under[at] ?? 0) * 0.85));
  return `#${mixed.map((part) => part.toString(16).padStart(2, "0")).join("")}`;
};

test("a badge reads at 4.5:1 and keeps its color: green stays green and red stays red, in every theme", () => {
  for (const item of book?.themes ?? []) {
    const derived = derivedOf(item);
    for (const state of pillStates) {
      const color = item.colors[state] ?? "";
      const text = derived?.[`${state}-text`] ?? "";
      expect([item.id, state, hueGap(hueOf(color), hueOf(text)) <= 12]).toEqual([
        item.id,
        state,
        true,
      ]);
      expect(strength(text)).toBeGreaterThanOrEqual(strength(color) * 0.6);
    }
    expect(stateNumbers(item).textOnPill).toBeGreaterThanOrEqual(4.5);
  }
});

test("the Bridge's own badges read at 4.5:1 over white and over the dark card", () => {
  const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const sides = (name: string) =>
    new RegExp(`--${name}: light-dark\\((#[0-9a-f]{6}), (#[0-9a-f]{6})\\);`).exec(css)?.slice(1) ??
    [];
  for (const name of ["green", "orange", "red"]) {
    const [texts, tints] = [sides(name === "red" ? "card-red-text" : `${name}-text`), sides(name)];
    for (const [side, card] of ["#ffffff", "#2a2a2a"].entries()) {
      expect(contrast(texts[side] ?? "", over(tints[side] ?? "", card))).toBeGreaterThanOrEqual(
        4.5,
      );
    }
  }
});
