import { invoke } from "@tauri-apps/api/core";
import type { Part } from "./FirstOpen.tsx";

export type Asked = {
  part: Part;
  waits?: true;
  at: number | null;
  framesPerSecond: 30 | 60;
  measured: boolean;
};

export function parseAsked(value: unknown): Asked | null {
  if (typeof value !== "object" || value === null) return null;
  const part: unknown = Reflect.get(value, "part");
  const at: unknown = Reflect.get(value, "at") ?? null;
  const frames: unknown = Reflect.get(value, "framesPerSecond");
  if (part !== "login" && part !== "film" && part !== "waiting") return null;
  if (at !== null && (typeof at !== "number" || !Number.isFinite(at) || at < 0)) return null;
  if (frames !== 30 && frames !== 60) return null;
  const measured = Reflect.get(value, "measured") === true;
  return part === "waiting"
    ? { part: "login", waits: true, at, framesPerSecond: frames, measured }
    : { part, at, framesPerSecond: frames, measured };
}

export async function firstOpenAsked(): Promise<Asked | null> {
  return parseAsked(await invoke("first_open"));
}
