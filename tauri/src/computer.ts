import { invoke } from "@tauri-apps/api/core";

export type Computer = "mac" | "windows";

export function parseComputer(value: unknown): Computer | null {
  return value === "mac" || value === "windows" ? value : null;
}

export function computerName(computer: Computer): string {
  return computer === "mac" ? "Mac" : "Windows";
}

export async function thisComputer(): Promise<Computer | null> {
  const answer: unknown = await invoke("this_computer");
  return parseComputer(answer);
}
