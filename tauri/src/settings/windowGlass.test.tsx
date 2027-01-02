import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { SettingsTab } from "../tabs/SettingsTab.tsx";
import { GlassRow, GlassRowView } from "./GlassRow.tsx";
import {
  glassLines,
  markRoot,
  parseGlassView,
  parseGlassWord,
  type GlassState,
  type GlassView,
} from "./windowGlass.ts";
import { settingsGlass } from "../words/settings.ts";

const onTen: GlassView = {
  choices: [
    { glass: "mica", label: "Mica", chosen: false, whyNot: "O Mica só existe no Windows 11." },
    { glass: "acrylic", label: "Acrylic", chosen: true, whyNot: null },
    { glass: "nenhum", label: "Nenhum", chosen: false, whyNot: null },
  ],
  inUse: "nenhum",
  nextOpening: true,
};

const read = (view: GlassView, problem: string | null = null): GlassState => ({
  state: "read",
  view,
  saving: false,
  problem,
});

test("only the three words come from the core as a glass", () => {
  expect(parseGlassWord("mica")).toBe("mica");
  expect(parseGlassWord("nenhum")).toBe("nenhum");
  expect(parseGlassWord("blur")).toBeNull();
  expect(parseGlassWord(3)).toBeNull();
});

test("the view from the core is checked before it becomes a type", () => {
  const wire: unknown = JSON.parse(JSON.stringify(onTen));
  expect(parseGlassView(wire)).toEqual(onTen);
  expect(parseGlassView({ ...onTen, inUse: "blur" })).toBeNull();
  expect(parseGlassView({ ...onTen, choices: [{ glass: "mica" }] })).toBeNull();
  expect(parseGlassView({ ...onTen, nextOpening: "sim" })).toBeNull();
  expect(parseGlassView(null)).toBeNull();
});

test("the lines say what the choice does, when it applies and why an option is off", () => {
  expect(glassLines(read(onTen))).toEqual([
    settingsGlass.acrylic(),
    settingsGlass.nextOpening(),
    "Mica: O Mica só existe no Windows 11.",
  ]);
  expect(glassLines(read({ ...onTen, nextOpening: false }, "Não consegui gravar"))).toEqual([
    settingsGlass.acrylic(),
    "Mica: O Mica só existe no Windows 11.",
    "Não consegui gravar",
  ]);
  expect(glassLines({ state: "reading" })).toEqual([settingsGlass.reading()]);
});

test("the row shows the three, the chosen one pressed and the missing one off", () => {
  const html = renderToStaticMarkup(<GlassRowView state={read(onTen)} onChoose={() => {}} />);
  expect(html).toContain(settingsGlass.name());
  expect(html).toMatch(/aria-pressed="true"[^>]*>Acrylic</);
  expect(html).toMatch(/disabled=""[^>]*title="O Mica só existe no Windows 11."[^>]*>Mica</);
  expect(html).toContain(settingsGlass.nextOpening());
});

test("the row starts reading, before the core answers", () => {
  const never = new Promise<never>(() => {});
  const html = renderToStaticMarkup(
    <GlassRow source={{ read: () => never, choose: () => never, inUse: () => never }} />,
  );
  expect(html).toContain(settingsGlass.reading());
});

test("the glass row is only in the Windows settings, inside the Neste Windows card", () => {
  const never = new Promise<never>(() => {});
  const source = {
    read: () => never,
    setAcceptsWarnings: () => never,
    setOpensWithWindows: () => never,
    logFolder: () => never,
    openLog: () => never,
  };
  const glass = { read: () => never, choose: () => never, inUse: () => never };
  const on = (computer: "windows" | "mac") =>
    renderToStaticMarkup(
      <SettingsTab here={{ state: "known", computer }} source={source} glass={glass} />,
    );
  const windows = on("windows");
  const top = windows.slice(
    windows.indexOf("<h2>Neste Windows</h2>"),
    windows.indexOf("<h2>Agentes</h2>"),
  );
  expect(top).toContain(`aria-label="${settingsGlass.name()}"`);
  expect(top.match(/<li>/g)?.length).toBe(2);
  expect(windows).not.toContain("<h2>Janela</h2>");
  expect(on("mac")).not.toContain(settingsGlass.name());
});

test("the page marks the root only when the window has an effect", () => {
  const root: { dataset: DOMStringMap } = { dataset: {} };
  markRoot(root, "mica");
  expect(root.dataset["glass"]).toBe("mica");
  markRoot(root, "nenhum");
  expect(root.dataset["glass"]).toBeUndefined();
});

test("in a settings row the three choices stay side by side, on the right", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  const start = css.indexOf(".rows li > .segmented {");
  expect(start).toBeGreaterThan(css.indexOf(".rows li > div {"));
  const rule = css.slice(start, css.indexOf("}", start));
  expect(rule).toContain("display: inline-flex");
  expect(rule).toContain("margin-left: auto");
});
