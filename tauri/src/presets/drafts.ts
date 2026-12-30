import type { TabId } from "../shell/tabs.ts";
import type { Preset } from "./presets.ts";

export type DraftKeeper = {
  read: () => Preset | null;
  keep: (draft: Preset | null) => void;
};

export function draftKeeper(): DraftKeeper {
  let kept: Preset | null = null;
  return {
    read: () => kept,
    keep: (draft) => {
      kept = draft;
    },
  };
}

export const drafts = draftKeeper();

export function asksBefore(from: TabId, to: TabId, keeper: DraftKeeper): boolean {
  return from === "presets" && to !== "presets" && keeper.read() !== null;
}
