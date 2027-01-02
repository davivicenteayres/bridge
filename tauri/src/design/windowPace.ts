import { invoke } from "@tauri-apps/api/core";
import { hasCard, SheetPace } from "./sheetPace.ts";

export const sheetPace = new SheetPace((word) => {
  invoke("sheets_say", { word }).catch(() => {});
});

export async function findPace(
  pace: SheetPace = sheetPace,
  forced: () => Promise<unknown> = () => invoke("sheets_forced"),
  card: () => boolean = hasCard,
): Promise<void> {
  if ((await forced().catch(() => false)) === true) pace.force();
  else pace.found(card());
}
