import { invoke } from "@tauri-apps/api/core";
import { eraseAsk, eraseTold } from "../words/erasing.ts";

export const goes = () => [eraseAsk.goesLinks(), eraseAsk.goesSettings(), eraseAsk.goesOpens()];
export const stays = () => [eraseAsk.staysAgents(), eraseAsk.staysProgram()];

export type ErasingSource = { erase: () => Promise<readonly string[]> };

export function refusedLines(error: unknown): readonly string[] {
  const lines = Array.isArray(error)
    ? error.filter((line): line is string => typeof line === "string" && line !== "")
    : [];
  return lines.length > 0 ? lines : [eraseTold.notOpened()];
}

export const coreErasing: ErasingSource = {
  erase: () => invoke("erase_here").then(() => [], refusedLines),
};
