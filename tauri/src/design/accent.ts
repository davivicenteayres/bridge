import { invoke } from "@tauri-apps/api/core";

export type Accent = { onLight: string; onDark: string };

export type AccentStyle = {
  setProperty: (name: string, value: string) => void;
  removeProperty: (name: string) => string;
};

export const accentTokens = {
  onLight: "--windows-accent-on-light",
  onDark: "--windows-accent-on-dark",
} as const;

const tone = /^#[0-9a-f]{6}$/;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseAccent(value: unknown): Accent | null {
  if (!isRecord(value)) return null;
  const onLight = value["onLight"];
  const onDark = value["onDark"];
  if (typeof onLight !== "string" || typeof onDark !== "string") return null;
  return tone.test(onLight) && tone.test(onDark) ? { onLight, onDark } : null;
}

export function markAccent(style: AccentStyle, accent: Accent | null): void {
  if (accent === null) {
    style.removeProperty(accentTokens.onLight);
    style.removeProperty(accentTokens.onDark);
    return;
  }
  style.setProperty(accentTokens.onLight, accent.onLight);
  style.setProperty(accentTokens.onDark, accent.onDark);
}

export async function readAccent(): Promise<Accent | null> {
  return parseAccent(await invoke("accent_colors"));
}
