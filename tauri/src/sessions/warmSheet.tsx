import type { PresetsState } from "../presets/presets.ts";
import {
  browserTimers,
  hiddenRender,
  warmOnce,
  type WarmSpan,
  type WarmTimers,
} from "../presets/warmScreen.tsx";
import { emptySheet, type Sheet, type SheetActions } from "./newSession.ts";
import { NewSessionCard } from "./NewSessionSheet.tsx";

const nothing = (): void => undefined;

export const restingSheetActions: SheetActions = {
  choose: nothing,
  put: nothing,
  type: nothing,
  open: nothing,
  accept: nothing,
  copy: nothing,
};

export function warmSheetState(presets: PresetsState): Sheet | null {
  if (presets.state !== "seen") return null;
  const chosen =
    presets.presets.find((preset) => preset.skipPermissions) ?? presets.presets[0] ?? null;
  if (chosen === null) return null;
  return {
    ...emptySheet,
    presets: { state: "read", list: presets.presets, choices: presets.choices },
    presetId: chosen.id,
  };
}

export type SheetMount = (sheet: Sheet, committed: () => void) => () => void;

export function warmSheetScreen(sheet: Sheet) {
  return (
    <div className="ask-dialog sheet-dialog">
      <NewSessionCard
        computer="windows"
        sheet={sheet}
        actions={restingSheetActions}
        onCancel={nothing}
      />
    </div>
  );
}

export const hiddenSheetMount: SheetMount = (sheet, committed) =>
  hiddenRender(warmSheetScreen(sheet), committed);

export function warmNewSessionSheet(
  presets: PresetsState,
  timers: WarmTimers = browserTimers,
  mount: SheetMount = hiddenSheetMount,
): Promise<WarmSpan | null> {
  const sheet = warmSheetState(presets);
  if (sheet === null) return Promise.resolve(null);
  return warmOnce((committed) => mount(sheet, committed), timers);
}
