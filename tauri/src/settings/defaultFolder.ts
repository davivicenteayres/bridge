import { invoke } from "@tauri-apps/api/core";
import { settingsFolders, settingsPage } from "../words/settings.ts";

export type FolderView = {
  folder: string | null;
  factory: string | null;
  chosen: boolean;
  problem: string | null;
};

export type FolderChosen = { view: FolderView; trusted: boolean };

export type FolderSource = {
  read: () => Promise<FolderView>;
  choose: (folder: string | null) => Promise<FolderChosen>;
};

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function isTextOrNull(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

export function parseFolderView(value: unknown): FolderView | null {
  if (!isRecord(value)) return null;
  const { folder, factory, chosen, problem } = value;
  if (!isTextOrNull(folder) || !isTextOrNull(factory) || !isTextOrNull(problem)) return null;
  return typeof chosen === "boolean" ? { folder, factory, chosen, problem } : null;
}

export function parseFolderChosen(value: unknown): FolderChosen | null {
  if (!isRecord(value) || typeof value["trusted"] !== "boolean") return null;
  const view = parseFolderView(value["view"]);
  return view && { view, trusted: value["trusted"] };
}

export function saidBy(error: unknown): string {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : settingsPage.noText();
}

export async function checked<T>(
  answer: Promise<unknown>,
  parse: (value: unknown) => T | null,
  strange: string = settingsFolders.strange(),
) {
  const value = parse(await answer);
  if (value === null) throw new Error(strange);
  return value;
}

export const coreFolder: FolderSource = {
  read: () => checked(invoke("default_folder"), parseFolderView),
  choose: (folder) => checked(invoke("choose_default_folder", { folder }), parseFolderChosen),
};
