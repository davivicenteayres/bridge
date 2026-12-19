import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { arrived, chose, opening } from "./opening.ts";

test("while nobody has chosen, the opening tab that arrives late is the one shown", () => {
  const first = opening("agents", false);
  expect(first).toEqual({ tab: "agents", start: "agents", chosen: false });
  expect(arrived(first, "bridge")).toEqual({ tab: "bridge", start: "bridge", chosen: false });
});

test("a tab the person chose stays when the opening tab arrives after it", () => {
  const settings = chose(opening("agents", false), "settings");
  expect(arrived(settings, "bridge")).toEqual({ tab: "settings", start: "bridge", chosen: true });
});

test("the build alert and the tray are choices too: a late opening tab does not pull them back", () => {
  const alerted = opening("agents", true);
  expect(alerted.tab).toBe("requests");
  expect(arrived(alerted, "bridge").tab).toBe("requests");
  const tray = chose(opening("agents", false), "bridge");
  expect(arrived(tray, "presets").tab).toBe("bridge");
});

test("the same opening tab again changes nothing", () => {
  const first = opening("bridge", false);
  expect(arrived(first, "bridge")).toBe(first);
  const settings = chose(first, "settings");
  expect(chose(settings, "settings")).toBe(settings);
});

test("the Shell is not keyed on the opening tab, so what is open survives its arrival", () => {
  const app = readFileSync(new URL("../App.tsx", import.meta.url), "utf8");
  const shell = app.slice(app.indexOf("<Shell"), app.indexOf("/>", app.indexOf("<Shell")));
  expect(shell).toContain("start={start}");
  expect(shell).not.toContain("key=");
});
