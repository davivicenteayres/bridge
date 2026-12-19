import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { choices, preset } from "../presets/fixtures.ts";
import type { PresetsState } from "../presets/presets.ts";
import type { WarmTimers } from "../presets/warmScreen.tsx";
import {
  restingSheetActions,
  warmNewSessionSheet,
  warmSheetScreen,
  warmSheetState,
  type SheetMount,
} from "./warmSheet.tsx";

const plain = preset({ id: "lead", name: "Lead" });
const bolt = preset({ id: "builder", name: "Builder", skipPermissions: true });
const seen: PresetsState = { state: "seen", presets: [plain, bolt], choices };

function fakeTimers() {
  const idle: (() => void)[] = [];
  const frames: (() => void)[] = [];
  let clock = 1000;
  const timers: WarmTimers = {
    idle: (run) => idle.push(run),
    frame: (run) => frames.push(run),
    now: () => {
      clock += 16.4;
      return clock;
    },
  };
  return { timers, idle, runFrame: () => frames.shift()?.() };
}

test("the warm sheet chooses a preset that acts without asking, so the ⚡ is drawn away from the click", () => {
  expect(warmSheetState(seen)?.presetId).toBe("builder");
  const none: PresetsState = { state: "seen", presets: [plain], choices };
  expect(warmSheetState(none)?.presetId).toBe("lead");
  expect(warmSheetState({ state: "seen", presets: [], choices })).toBeNull();
  expect(warmSheetState({ state: "looking" })).toBeNull();
  expect(warmSheetState({ state: "failed", why: "x" })).toBeNull();
  const sheet = warmSheetState(seen);
  expect(sheet?.presets).toEqual({ state: "read", list: [plain, bolt], choices });
});

test("the warm sheet is the real card with the dialog's classes but no dialog, with the ⚡ in the list and in the note", () => {
  const sheet = warmSheetState(seen);
  if (sheet === null) throw new Error("sem folha");
  const page = renderToStaticMarkup(warmSheetScreen(sheet));
  expect(page.startsWith('<div class="ask-dialog sheet-dialog">')).toBe(true);
  expect(page).not.toContain("<dialog");
  expect(page).toContain('<option value="builder" selected="">Builder  ⚡</option>');
  expect(page).toContain('class="warning"');
});

test("the hidden sheet mounts only when the page is idle and leaves after two frames", async () => {
  const { timers, idle, runFrame } = fakeTimers();
  const said: string[] = [];
  const commits: (() => void)[] = [];
  const mount: SheetMount = (sheet, committed) => {
    said.push(`montou ${sheet.presetId}`);
    commits.push(committed);
    return () => said.push("desmontou");
  };
  const warmed = warmNewSessionSheet(seen, timers, mount);
  expect(said).toEqual([]);
  idle.shift()?.();
  expect(said).toEqual(["montou builder"]);
  commits[0]?.();
  runFrame();
  expect(said).toEqual(["montou builder"]);
  runFrame();
  expect(said).toEqual(["montou builder", "desmontou"]);
  expect(await warmed).toEqual({ fromMs: 1016, commitMs: 1033, toMs: 1049 });
});

test("without a list already seen the sheet is not warmed, and nothing is mounted", async () => {
  const { timers, idle } = fakeTimers();
  let mounted = false;
  const mount: SheetMount = () => {
    mounted = true;
    return () => undefined;
  };
  expect(await warmNewSessionSheet({ state: "looking" }, timers, mount)).toBeNull();
  expect(idle).toEqual([]);
  expect(mounted).toBe(false);
});

test("the warm sheet never calls the core: no hook that reads, no invoke, and its buttons do nothing", () => {
  const source = readFileSync(new URL("./warmSheet.tsx", import.meta.url), "utf8");
  for (const word of ["useNewSession", "invoke", "showModal", "createPortal", "Modal"])
    expect(source).not.toContain(word);
  expect(restingSheetActions.open()).toBeUndefined();
  expect(restingSheetActions.choose("lead")).toBeUndefined();
});
